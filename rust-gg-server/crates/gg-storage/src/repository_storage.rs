use std::collections::HashMap;
use tracing::info;
use crate::types::{RepoStorage, OriginalRepoInfo, FilteredRepoInfo, RepositoryInfo, RepositoryStats};
use gg_git::GitOperations;

pub struct RepositoryStorage {
    pub storage: RepoStorage,
}

impl Default for RepositoryStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl RepositoryStorage {
    pub fn new() -> Self {
        Self {
            storage: RepoStorage::default(),
        }
    }

    pub fn initialize_repository(&mut self, path: String) -> Result<String, String> {
        if self.storage.repos.contains_key(&path) {
            return Ok(format!("Repository {path} already exists in storage"));
        }

        let commits = GitOperations::get_all_commits(&path)?;

        let repo_info = OriginalRepoInfo {
            commits,
            filtered_repos_info: HashMap::new(),
        };

        self.storage.repos.insert(path.clone(), repo_info);
        info!("Repository {} initialized in storage", path);
        Ok(format!("Repository {path} initialized in storage"))
    }

    pub fn get_persistent_path(&self, original_path: &str, role: &str) -> String {
        let repo_name = std::path::Path::new(original_path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("repo");

        format!("/srv/git/filtered/{}-{}", repo_name.replace(".git", ""), role)
    }

    pub fn cleanup_orphaned_repositories(&mut self) -> usize {
        let mut removed_count = 0;
        let mut to_remove = Vec::new();

        for (original_path, repo_info) in &self.storage.repos {
            for (role, filtered_info) in &repo_info.filtered_repos_info {
                if !std::path::Path::new(&filtered_info.repo_path).exists() {
                    to_remove.push((original_path.clone(), role.clone()));
                }
            }
        }

        for (original_path, role) in to_remove {
            if let Some(repo_info) = self.storage.repos.get_mut(&original_path) {
                if repo_info.filtered_repos_info.remove(&role).is_some() {
                    removed_count += 1;
                }
            }
        }

        removed_count
    }

    pub fn get_repository_info(&self) -> Vec<RepositoryInfo> {
        self.storage.repos
            .iter()
            .map(|(original_path, repo_info)| RepositoryInfo {
                id: original_path.clone(),
                original_path: original_path.clone(),
                cached_roles: repo_info.filtered_repos_info.keys().cloned().collect(),
            })
            .collect()
    }

    pub fn get_statistics(&self) -> RepositoryStats {
        let total_repositories = self.storage.repos.len();
        let mut role1_cached = 0;
        let mut role2_cached = 0;

        for repo_info in self.storage.repos.values() {
            if repo_info.filtered_repos_info.contains_key("test_role1") {
                role1_cached += 1;
            }
            if repo_info.filtered_repos_info.contains_key("test_role2") {
                role2_cached += 1;
            }
        }

        RepositoryStats {
            total_repositories,
            role1_cached,
            role2_cached,
        }
    }

    pub fn contains_repository(&self, path: &str) -> bool {
        self.storage.repos.contains_key(path)
    }

    pub fn get_repository(&self, path: &str) -> Option<&OriginalRepoInfo> {
        self.storage.repos.get(path)
    }

    pub fn get_repository_mut(&mut self, path: &str) -> Option<&mut OriginalRepoInfo> {
        self.storage.repos.get_mut(path)
    }

    pub fn update_filtered_repo_info(
        &mut self,
        original_path: &str,
        role: &str,
        filtered_info: FilteredRepoInfo
    ) -> Result<(), String> {
        let repo_info = self.storage.repos.get_mut(original_path)
            .ok_or_else(|| format!("Repository not found in storage: {original_path}"))?;

        repo_info.filtered_repos_info.insert(role.to_string(), filtered_info);
        Ok(())
    }

    pub fn mark_all_filtered_repos_for_update(&mut self, original_path: &str) -> Result<(), String> {
        let repo_info = self.storage.repos.get_mut(original_path)
            .ok_or_else(|| format!("Repository not found in storage: {original_path}"))?;

        for filtered_info in repo_info.filtered_repos_info.values_mut() {
            filtered_info.need_update = true;
        }

        Ok(())
    }

    pub fn update_repository_commits(&mut self, original_path: &str, commits: Vec<String>) -> Result<(), String> {
        let repo_info = self.storage.repos.get_mut(original_path)
            .ok_or_else(|| format!("Repository not found in storage: {original_path}"))?;

        repo_info.commits = commits;
        Ok(())
    }

    pub fn find_client_repo(&self, client_commit: &str) -> Option<(&str, &str)> {
        for (original_path, repo_info) in &self.storage.repos {
            for (role, filtered_info) in &repo_info.filtered_repos_info {
                if filtered_info.commits.contains(&client_commit.to_string()) {
                    return Some((original_path, role));
                }
            }
        }
        None
    }
}
