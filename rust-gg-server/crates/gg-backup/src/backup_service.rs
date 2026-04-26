use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tokio::time;
use tracing::{info, error};
use gg_storage::RepositoryStorage;
use crate::backup_manager::BackupManager;

pub struct BackupService {
    backup_manager: Arc<BackupManager>,
    storage: Arc<RwLock<RepositoryStorage>>,
    backup_interval: Duration,
}

impl BackupService {
    pub fn new(
        backup_manager: Arc<BackupManager>,
        storage: Arc<RwLock<RepositoryStorage>>,
        backup_interval_hours: u64,
    ) -> Self {
        Self {
            backup_manager,
            storage,
            backup_interval: Duration::from_secs(backup_interval_hours * 3600),
        }
    }

    pub async fn start(self: Arc<Self>) {
        info!("Starting backup service with interval: {:?}", self.backup_interval);

        let mut interval = time::interval(self.backup_interval);

        loop {
            interval.tick().await;
            info!("Running periodic backup");

            if let Err(e) = self.run_backup_cycle().await {
                error!("Backup cycle failed: {}", e);
            }
        }
    }

    async fn run_backup_cycle(&self) -> Result<(), String> {
        let storage = self.storage.read().await;

        let mut total_backed_up = 0;
        let mut total_failed = 0;

        for (original_path, repo_info) in &storage.storage.repos {
            for (role, filtered_info) in &repo_info.filtered_repos_info {
                if !std::path::Path::new(&filtered_info.repo_path).exists() {
                    info!("Skipping backup for {}/{} - not found on disk", original_path, role);
                    continue;
                }

                match self.backup_manager.backup_filtered_repo(
                    original_path,
                    role,
                    filtered_info,
                ).await {
                    Ok(result) => {
                        info!("Backup successful: {}/{} - {} commits",
                              original_path, role, result.commits_backed_up);
                        total_backed_up += 1;
                    }
                    Err(e) => {
                        error!("Backup failed for {}/{}: {}", original_path, role, e);
                        total_failed += 1;
                    }
                }
            }
        }

        info!("Backup cycle completed: {} successful, {} failed", total_backed_up, total_failed);
        Ok(())
    }

    pub async fn trigger_backup(&self) -> Result<(), String> {
        info!("Manually triggered backup cycle");
        self.run_backup_cycle().await
    }
}

