use std::process::Command;
use crate::types::RoleConfig;

pub struct FileOperations;

impl FileOperations {
    pub fn apply_filtering(
        &self,
        work_dir: &str,
        role_config: &RoleConfig
    ) -> Result<(), String> {
        if role_config.exclude_files.is_empty()
            && role_config.exclude_paths.is_empty()
            && role_config.exclude_patterns.is_empty()
        {
            return Ok(());
        }

        let mut files_to_remove = Vec::new();
        let mut paths_to_remove = Vec::new();

        files_to_remove.extend(role_config.exclude_files.iter().cloned());

        paths_to_remove.extend(role_config.exclude_paths.iter().cloned());

        for pattern in &role_config.exclude_patterns {
            if let Ok(pattern_files) = Self::find_files_by_pattern(work_dir, pattern) {
                files_to_remove.extend(pattern_files);
            }
        }

        if !files_to_remove.is_empty() {
            Self::batch_remove_files(work_dir, &files_to_remove)?;
        }

        if !paths_to_remove.is_empty() {
            Self::batch_remove_paths(work_dir, &paths_to_remove)?;
        }

        Ok(())
    }

    pub fn find_files_by_pattern(work_dir: &str, pattern: &str) -> Result<Vec<String>, String> {
        let output = Command::new("git")
            .args(["ls-files", pattern])
            .current_dir(work_dir)
            .output()
            .map_err(|e| format!("Failed to find files for pattern {pattern}: {e}"))?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let files: Vec<String> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .collect();

        Ok(files)
    }

    pub fn batch_remove_files(work_dir: &str, files: &[String]) -> Result<(), String> {
        const CHUNK_SIZE: usize = 50;

        for chunk in files.chunks(CHUNK_SIZE) {
            let mut args = vec!["rm", "--quiet", "--ignore-unmatch"];
            args.extend(chunk.iter().map(|s| s.as_str()));

            let output = Command::new("git")
                .args(&args)
                .current_dir(work_dir)
                .output()
                .map_err(|e| format!("Failed to remove files: {e}"))?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                if !stderr.contains("did not match any files") {
                    tracing::warn!("Some files could not be removed: {}", stderr);
                }
            }
        }

        Ok(())
    }

    pub fn batch_remove_paths(work_dir: &str, paths: &[String]) -> Result<(), String> {
        for path in paths {
            let output = Command::new("git")
                .args(["rm", "-r", "--quiet", "--ignore-unmatch", path])
                .current_dir(work_dir)
                .output()
                .map_err(|e| format!("Failed to remove path {path}: {e}"))?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                if !stderr.contains("did not match any files") {
                    tracing::warn!("Could not remove path {}: {}", path, stderr);
                }
            }
        }

        Ok(())
    }

    pub fn is_directory_empty(work_dir: &str) -> Result<bool, String> {
        let output = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(work_dir)
            .output()
            .map_err(|e| format!("Failed to check git status: {e}"))?;

        Ok(String::from_utf8_lossy(&output.stdout).trim().is_empty())
    }

    pub fn has_files(work_dir: &str) -> Result<bool, String> {
        let output = Command::new("git")
            .args(["ls-files"])
            .current_dir(work_dir)
            .output()
            .map_err(|e| format!("Failed to list files: {e}"))?;

        Ok(!String::from_utf8_lossy(&output.stdout).trim().is_empty())
    }

    pub fn count_files(work_dir: &str) -> Result<usize, String> {
        let output = Command::new("git")
            .args(["ls-files"])
            .current_dir(work_dir)
            .output()
            .map_err(|e| format!("Failed to count files: {e}"))?;

        let count = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count();

        Ok(count)
    }
}
