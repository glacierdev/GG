use std::process::Command;
use gg_git::{GitOperations, execute_git_command, get_commit_info};
use gg_storage::FileOperations;
use gg_storage::RoleConfig;

pub struct CherryPickManager {
    _git_ops: GitOperations,
    file_ops: FileOperations,
}

impl Default for CherryPickManager {
    fn default() -> Self {
        Self::new()
    }
}

impl CherryPickManager {
    pub fn new() -> Self {
        Self {
            _git_ops: GitOperations,
            file_ops: FileOperations,
        }
    }

    #[allow(clippy::type_complexity)]
    pub fn update_filtered_repository(
        &self,
        original_path: &str,
        filtered_path: &str,
        commits_to_process: &[String],
        role_config: &RoleConfig,
        _on_commit_success: Option<&mut dyn FnMut(&str) -> Result<(), String>>
    ) -> Result<Vec<String>, String> {
        if commits_to_process.is_empty() {
            return Ok(Vec::new());
        }

        let workspace = CherryPickWorkspace::new();

        self.setup_workspace(&workspace, filtered_path, original_path)?;

        let successful_commits = self.process_commits(&workspace, original_path, role_config, commits_to_process)?;

        execute_git_command(
            &["push", "origin", "master"],
            &workspace.temp_dir,
            "Failed to push cherry-picked commits"
        )?;

        Ok(successful_commits)
    }

    fn setup_workspace(
        &self,
        workspace: &CherryPickWorkspace,
        filtered_repo_path: &str,
        original_path: &str
    ) -> Result<(), String> {
        execute_git_command(
            &["clone", filtered_repo_path, &workspace.temp_dir],
            ".",
            "Failed to clone filtered repo"
        )?;

        execute_git_command(
            &["remote", "add", "original", original_path],
            &workspace.temp_dir,
            "Failed to add original remote"
        )?;

        execute_git_command(
            &["fetch", "original"],
            &workspace.temp_dir,
            "Failed to fetch from original"
        )?;

        Ok(())
    }

    fn process_commits(
        &self,
        workspace: &CherryPickWorkspace,
        original_path: &str,
        role_config: &RoleConfig,
        commits: &[String]
    ) -> Result<Vec<String>, String> {
        let mut successful_commits = Vec::new();

        for commit_hash in commits {
            match self.process_single_commit(workspace, original_path, role_config, commit_hash) {
                Ok(()) => {
                    successful_commits.push(commit_hash.clone());
                }
                Err(e) => {
                    tracing::warn!("Skipped commit {}: {}", commit_hash, e);
                    let _ = execute_git_command(&["reset", "--hard", "HEAD"], &workspace.temp_dir, "Reset failed");
                }
            }
        }

        Ok(successful_commits)
    }

    fn process_single_commit(
        &self,
        workspace: &CherryPickWorkspace,
        original_path: &str,
        role_config: &RoleConfig,
        commit_hash: &str
    ) -> Result<(), String> {
        if execute_git_command(
            &["cherry-pick", commit_hash, "--no-commit"],
            &workspace.temp_dir,
            "Cherry-pick failed"
        ).is_err() {
            let _ = execute_git_command(&["cherry-pick", "--abort"], &workspace.temp_dir, "Abort failed");
            return Err("Cherry-pick conflict".to_string());
        }

        self.file_ops.apply_filtering(&workspace.temp_dir, role_config)?;

        if GitOperations::is_empty_commit(&workspace.temp_dir)? {
            execute_git_command(&["reset", "--hard", "HEAD"], &workspace.temp_dir, "Reset failed")?;
            return Err("Commit became empty after filtering".to_string());
        }

        let (author_name, author_email, commit_message) = get_commit_info(original_path, commit_hash)?;

        let commit_msg = format!("Orig_message: {commit_message}\n\ncommit-hash: {commit_hash}");
        let output = Command::new("git")
            .args(["commit", "-m", &commit_msg])
            .env("GIT_AUTHOR_NAME", &author_name)
            .env("GIT_AUTHOR_EMAIL", &author_email)
            .env("GIT_COMMITTER_NAME", "GG Filter")
            .env("GIT_COMMITTER_EMAIL", "filter@gg.local")
            .current_dir(&workspace.temp_dir)
            .output()
            .map_err(|e| format!("Failed to commit: {e}"))?;

        if !output.status.success() {
            return Err(format!("Commit failed: {}", String::from_utf8_lossy(&output.stderr)));
        }

        Ok(())
    }
}

pub struct CherryPickWorkspace {
    pub temp_dir: String,
}

impl Default for CherryPickWorkspace {
    fn default() -> Self {
        Self::new()
    }
}

impl CherryPickWorkspace {
    pub fn new() -> Self {
        Self {
            temp_dir: format!("/tmp/cherry-pick-work-{}", uuid::Uuid::new_v4()),
        }
    }
}

impl Drop for CherryPickWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.temp_dir);
    }
}
