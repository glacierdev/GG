use sqlx::postgres::{PgPool, PgPoolOptions};
use sqlx::{Postgres, Transaction};
use tracing::info;
use chrono::Utc;
use gg_storage::types::FilteredRepoInfo;
use gg_git::GitOperations;
use crate::models::{BackupResult, RestoreResult, DbFilteredRepo};

pub struct BackupManager {
    pool: PgPool,
}

impl BackupManager {
    pub async fn new(database_url: &str) -> Result<Self, String> {
        info!("Connecting to backup database: {}", database_url);

        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(database_url)
            .await
            .map_err(|e| format!("Failed to connect to database: {e}"))?;

        info!("Successfully connected to backup database");

        Ok(Self { pool })
    }

    pub async fn backup_filtered_repo(
        &self,
        original_path: &str,
        role: &str,
        filtered_info: &FilteredRepoInfo,
    ) -> Result<BackupResult, String> {
        info!("Starting backup for {}/{}", original_path, role);

        let mut tx = self.pool.begin().await
            .map_err(|e| format!("Failed to start transaction: {e}"))?;

        let repo_id = self.ensure_repository_exists(&mut tx, original_path).await?;

        let filtered_repo_id = self.upsert_filtered_repo(
            &mut tx,
            repo_id,
            role,
            filtered_info,
        ).await?;

        let commit_metadata = self.get_commit_metadata(&filtered_info.repo_path, &filtered_info.commits)?;

        sqlx::query("DELETE FROM commits WHERE filtered_repo_id = $1")
            .bind(filtered_repo_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to delete old commits: {e}"))?;

        let mut commits_backed_up = 0;
        for (order, (commit_hash, metadata)) in filtered_info.commits.iter().zip(commit_metadata.iter()).enumerate() {
            sqlx::query(
                r#"
                INSERT INTO commits
                (filtered_repo_id, commit_hash, commit_order, commit_message, author_name, author_email)
                VALUES ($1, $2, $3, $4, $5, $6)
                "#
            )
            .bind(filtered_repo_id)
            .bind(commit_hash)
            .bind(order as i32)
            .bind(&metadata.message)
            .bind(&metadata.author_name)
            .bind(&metadata.author_email)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to insert commit {commit_hash}: {e}"))?;

            commits_backed_up += 1;
        }

        sqlx::query("UPDATE filtered_repos SET last_backup_at = NOW() WHERE id = $1")
            .bind(filtered_repo_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to update backup timestamp: {e}"))?;

        sqlx::query(
            r#"
            INSERT INTO backup_metadata
            (operation_type, repository_path, role, status, message, completed_at)
            VALUES ($1, $2, $3, $4, $5, NOW())
            "#
        )
        .bind("backup")
        .bind(original_path)
        .bind(role)
        .bind("completed")
        .bind(format!("Backed up {commits_backed_up} commits"))
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("Failed to log backup: {e}"))?;

        tx.commit().await
            .map_err(|e| format!("Failed to commit transaction: {e}"))?;

        info!("Successfully backed up {}/{} with {} commits", original_path, role, commits_backed_up);

        Ok(BackupResult {
            success: true,
            repository_path: original_path.to_string(),
            role: role.to_string(),
            commits_backed_up,
            message: format!("Successfully backed up {commits_backed_up} commits"),
            timestamp: Utc::now(),
        })
    }

    pub async fn restore_filtered_repo(
        &self,
        original_path: &str,
        role: &str,
    ) -> Result<RestoreResult, String> {
        info!("Starting restore for {}/{}", original_path, role);

        let repo_id: i32 = sqlx::query_scalar(
            "SELECT id FROM repositories WHERE original_path = $1"
        )
        .bind(original_path)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| format!("Failed to query repository: {e}"))?
        .ok_or_else(|| format!("Repository not found in backup: {original_path}"))?;

        let filtered_repo: DbFilteredRepo = sqlx::query_as::<_, (i32, String, String, bool, Option<String>)>(
            "SELECT id, role, repo_path, need_update, last_backup_at::text
             FROM filtered_repos
             WHERE repository_id = $1 AND role = $2"
        )
        .bind(repo_id)
        .bind(role)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| format!("Failed to query filtered repo: {e}"))?
        .map(|(id, role, repo_path, need_update, last_backup_at)| {
            DbFilteredRepo {
                id,
                repository_id: repo_id,
                role,
                repo_path,
                need_update,
                created_at: Utc::now(),
                updated_at: Utc::now(),
                last_backup_at: last_backup_at.and_then(|s| s.parse().ok()),
            }
        })
        .ok_or_else(|| format!("Filtered repo not found in backup: {original_path}/{role}"))?;

        let commits: Vec<String> = sqlx::query_scalar(
            "SELECT commit_hash FROM commits
             WHERE filtered_repo_id = $1
             ORDER BY commit_order ASC"
        )
        .bind(filtered_repo.id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to fetch commits: {e}"))?;

        if commits.is_empty() {
            return Err(format!("No commits found in backup for {original_path}/{role}"));
        }

        sqlx::query(
            r#"
            INSERT INTO backup_metadata
            (operation_type, repository_path, role, status, message, completed_at)
            VALUES ($1, $2, $3, $4, $5, NOW())
            "#
        )
        .bind("restore")
        .bind(original_path)
        .bind(role)
        .bind("completed")
        .bind(format!("Restored {} commits", commits.len()))
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to log restore: {e}"))?;

        info!("Successfully restored {}/{} with {} commits from backup",
              original_path, role, commits.len());

        Ok(RestoreResult {
            success: true,
            repository_path: original_path.to_string(),
            role: role.to_string(),
            commits_restored: commits.len(),
            message: format!("Restored {} commits from backup", commits.len()),
            timestamp: Utc::now(),
        })
    }

    pub async fn has_backup(
        &self,
        original_path: &str,
        role: &str,
    ) -> Result<bool, String> {
        let exists: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM filtered_repos fr
                JOIN repositories r ON fr.repository_id = r.id
                WHERE r.original_path = $1 AND fr.role = $2
            )
            "#
        )
        .bind(original_path)
        .bind(role)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| format!("Failed to check backup existence: {e}"))?;

        Ok(exists)
    }

    async fn ensure_repository_exists(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        original_path: &str,
    ) -> Result<i32, String> {
        let existing: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM repositories WHERE original_path = $1"
        )
        .bind(original_path)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| format!("Failed to query repository: {e}"))?;

        if let Some(id) = existing {
            return Ok(id);
        }

        let id: i32 = sqlx::query_scalar(
            "INSERT INTO repositories (original_path) VALUES ($1) RETURNING id"
        )
        .bind(original_path)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| format!("Failed to insert repository: {e}"))?;

        Ok(id)
    }

    async fn upsert_filtered_repo(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        repository_id: i32,
        role: &str,
        filtered_info: &FilteredRepoInfo,
    ) -> Result<i32, String> {
        let existing: Option<i32> = sqlx::query_scalar(
            "SELECT id FROM filtered_repos WHERE repository_id = $1 AND role = $2"
        )
        .bind(repository_id)
        .bind(role)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| format!("Failed to query filtered repo: {e}"))?;

        if let Some(id) = existing {
            sqlx::query(
                r#"
                UPDATE filtered_repos
                SET repo_path = $1, need_update = $2, updated_at = NOW()
                WHERE id = $3
                "#
            )
            .bind(&filtered_info.repo_path)
            .bind(filtered_info.need_update)
            .bind(id)
            .execute(&mut **tx)
            .await
            .map_err(|e| format!("Failed to update filtered repo: {e}"))?;

            return Ok(id);
        }

        let id: i32 = sqlx::query_scalar(
            r#"
            INSERT INTO filtered_repos (repository_id, role, repo_path, need_update)
            VALUES ($1, $2, $3, $4)
            RETURNING id
            "#
        )
        .bind(repository_id)
        .bind(role)
        .bind(&filtered_info.repo_path)
        .bind(filtered_info.need_update)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| format!("Failed to insert filtered repo: {e}"))?;

        Ok(id)
    }

    fn get_commit_metadata(
        &self,
        repo_path: &str,
        commits: &[String],
    ) -> Result<Vec<gg_git::CommitInfo>, String> {
        let mut metadata = Vec::new();

        for commit_hash in commits {
            let info = GitOperations::get_commit_info(repo_path, commit_hash)
                .unwrap_or_else(|_| gg_git::CommitInfo {
                    hash: commit_hash.clone(),
                    author_name: "Unknown".to_string(),
                    author_email: "unknown@unknown".to_string(),
                    message: commit_hash.clone(),
                });
            metadata.push(info);
        }

        Ok(metadata)
    }
}

