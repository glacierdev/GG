use tracing::{info, warn};
use std::sync::Arc;
use gg_storage::{FilterStatus, FilteredRepoInfo, RepositoryInfo, RepositoryStats};
use crate::cherry_pick::CherryPickManager;
use gg_storage::{RepositoryStorage, ChangeDetector, ChangeInfo, RoleConfig};
use gg_git::GitOperations;
use crate::{Rules, create_persistent_filtered_repo};
use gg_backup::BackupManager;

pub struct RepositoryManager {
    storage: RepositoryStorage,
    cherry_pick: CherryPickManager,
    backup_manager: Option<Arc<BackupManager>>,
}

impl Default for RepositoryManager {
    fn default() -> Self {
        Self::new()
    }
}

impl RepositoryManager {
    pub fn new() -> Self {
        Self {
            storage: RepositoryStorage::new(),
            cherry_pick: CherryPickManager::new(),
            backup_manager: None,
        }
    }

    pub fn set_backup_manager(&mut self, backup_manager: Arc<BackupManager>) {
        self.backup_manager = Some(backup_manager);
    }

    pub fn get_backup_manager(&self) -> Option<Arc<BackupManager>> {
        self.backup_manager.clone()
    }

    pub fn initialize_repo(&mut self, path: String) -> Result<String, String> {
        self.storage.initialize_repository(path)
    }

    pub fn get_filtered_path(&mut self, original_path: &str, role: &str) -> Result<FilterStatus, String> {
        tracing::debug!("get_filtered_path: original={}, role={}", original_path, role);

        let rules = Rules::load()?;
        let role_config = rules.get_role_config(original_path, role)?;

        if role_config.exclude_files.is_empty()
            && role_config.exclude_patterns.is_empty()
            && role_config.exclude_paths.is_empty()
        {
            tracing::debug!("Role {} has no exclusions", role);
            return Ok(FilterStatus::NoFilteringNeeded);
        }

        if !self.storage.contains_repository(original_path) {
            self.initialize_repo(original_path.to_string())?;
        }

        let change_info = self.detect_original_changes_with_cherry_pick_info(original_path)?;

        let repo_info = self.storage.get_repository(original_path).unwrap();

        if let Some(filtered_info) = repo_info.filtered_repos_info.get(role) {
            if filtered_info.need_update || !change_info.new_commits.is_empty() {
                Ok(FilterStatus::FilteringRequired)
            } else if std::path::Path::new(&filtered_info.repo_path).exists() {
                Ok(FilterStatus::Cached(filtered_info.repo_path.clone()))
            } else {
                tracing::warn!("Cached filtered repo path no longer exists: {}", filtered_info.repo_path);

                if let Some(backup_mgr) = &self.backup_manager {
                    match tokio::runtime::Runtime::new().unwrap().block_on(backup_mgr.has_backup(original_path, role)) {
                        Ok(true) => {
                            match tokio::runtime::Runtime::new().unwrap().block_on(backup_mgr.restore_filtered_repo(original_path, role)) {
                                Ok(result) => {
                                    info!("Restored backup metadata: {}", result.message);
                                    return Ok(FilterStatus::FilteringRequired);
                                }
                                Err(e) => {
                                    warn!("Failed to restore from backup: {}", e);
                                    return Ok(FilterStatus::FilteringRequired);
                                }
                            }
                        }
                        Ok(false) => {
                            info!("No backup found for {}/{}", original_path, role);
                        }
                        Err(e) => {
                            warn!("Failed to check backup: {}", e);
                        }
                    }
                }

                Ok(FilterStatus::FilteringRequired)
            }
        } else {
            Ok(FilterStatus::FilteringRequired)
        }
    }

    pub fn perform_filtering(&mut self, original_path: &str, role: &str) -> Result<String, String> {
        let rules = Rules::load()?;
        let role_config = rules.get_role_config(original_path, role)?;

        let filtered_repo_path = self.storage.get_persistent_path(original_path, role);

        let repo_info = self.storage.get_repository(original_path).unwrap();

        let exists_in_metadata = repo_info.filtered_repos_info.contains_key(role);
        let exists_on_disk = std::path::Path::new(&filtered_repo_path).exists();
        let is_first_time = !exists_in_metadata || !exists_on_disk;

        if exists_in_metadata && !exists_on_disk {
            tracing::warn!("Filtered repo metadata exists but directory missing - recreating");
        }

        if is_first_time {
            info!("Creating new filtered repo for role {}: {}", role, filtered_repo_path);
            create_persistent_filtered_repo(original_path, &filtered_repo_path, role_config)?;

            let filtered_commits = GitOperations::get_all_commits(&filtered_repo_path)?;

            let filtered_info = FilteredRepoInfo {
                repo_path: filtered_repo_path.clone(),
                need_update: false,
                commits: filtered_commits,
            };

            self.storage.update_filtered_repo_info(original_path, role, filtered_info)?;
        } else {
            info!("Updating filtered repo for role {}: {}", role, filtered_repo_path);

            let current_commits = GitOperations::get_all_commits(original_path)?;
            let repo_info = self.storage.get_repository(original_path).unwrap();
            let filtered_commits = if let Some(filtered_info) = repo_info.filtered_repos_info.get(role) {
                filtered_info.commits.clone()
            } else {
                Vec::new()
            };

            let new_commits = ChangeDetector::calculate_commits_to_process(&current_commits, &filtered_commits);

            self.update_filtered_repo_with_incremental_state(
                original_path,
                &filtered_repo_path,
                role_config,
                new_commits,
                role
            )?;
        }

        Ok(filtered_repo_path)
    }

    fn update_filtered_repo_with_incremental_state(
        &mut self,
        original_path: &str,
        filtered_repo_path: &str,
        role_config: &RoleConfig,
        new_commits: Vec<String>,
        role: &str
    ) -> Result<(), String> {
        if new_commits.is_empty() {
            return Ok(());
        }

        for commit_hash in new_commits {
            let _successful_commits = self.cherry_pick.update_filtered_repository(
                original_path,
                filtered_repo_path,
                &[commit_hash.clone()],
                role_config,
                None
            )?;

            let current_filtered_commits = GitOperations::get_all_commits(filtered_repo_path)?;
            let updated_info = FilteredRepoInfo {
                repo_path: filtered_repo_path.to_string(),
                need_update: false,
                commits: current_filtered_commits,
            };
            self.storage.update_filtered_repo_info(original_path, role, updated_info)?;
        }

        Ok(())
    }


    fn detect_original_changes_with_cherry_pick_info(
        &mut self,
        repo_path: &str
    ) -> Result<ChangeInfo, String> {
        let stored_commits = {
            let repo_info = self.storage.get_repository(repo_path)
                .ok_or_else(|| format!("Repository not found in storage: {repo_path}"))?;
            repo_info.commits.clone()
        };

        let change_info = ChangeDetector::detect_changes(repo_path, &stored_commits)?;

        if change_info.has_changes {
            self.storage.mark_all_filtered_repos_for_update(repo_path)?;

            let current_commits = GitOperations::get_all_commits(repo_path)?;
            self.storage.update_repository_commits(repo_path, current_commits)?;
        }

        Ok(change_info)
    }

    pub fn find_client_repo(&self, client_commit: &str) -> Option<(&str, &str)> {
        self.storage.find_client_repo(client_commit)
    }

    pub fn cleanup_old_repos(&mut self) -> usize {
        self.storage.cleanup_orphaned_repositories()
    }

    pub fn get_all_repositories(&self) -> Vec<RepositoryInfo> {
        self.storage.get_repository_info()
    }

    pub fn get_stats(&self) -> RepositoryStats {
        self.storage.get_statistics()
    }

    pub fn get_storage(&self) -> &RepositoryStorage {
        &self.storage
    }

    pub fn get_storage_mut(&mut self) -> &mut RepositoryStorage {
        &mut self.storage
    }
}
