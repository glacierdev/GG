use gg_storage::RoleConfig;
use gg_git::GitOperations;

pub fn create_persistent_filtered_repo_with_trailers(
    original_repo: &str,
    persistent_repo_path: &str,
    role_config: &RoleConfig,
) -> Result<(), String> {
    use std::process::Command;
    use tracing::info;

    info!("Creating filtered repo: {}", persistent_repo_path);

    if let Some(parent) = std::path::Path::new(persistent_repo_path).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create persistent repo parent directory: {e}"))?;
    }

    if std::path::Path::new(persistent_repo_path).exists() {
        std::fs::remove_dir_all(persistent_repo_path)
            .map_err(|e| format!("Failed to remove existing filtered repo: {e}"))?;
    }

    let init_output = Command::new("git")
        .args(["init", "--bare", persistent_repo_path])
        .output()
        .map_err(|e| format!("Failed to init bare repo: {e}"))?;

    if !init_output.status.success() {
        return Err(format!(
            "Git init failed: {}",
            String::from_utf8_lossy(&init_output.stderr)
        ));
    }

    let original_commits = GitOperations::get_all_commits(original_repo)?;
    if original_commits.is_empty() {
        info!("Original repository has no commits");
        return Ok(());
    }

    let temp_work_dir = format!("/tmp/filter-work-{}", uuid::Uuid::new_v4());

    std::fs::create_dir_all(&temp_work_dir)
        .map_err(|e| format!("Failed to create temp work dir: {e}"))?;

    let init_work_output = Command::new("git")
        .args(["init"])
        .current_dir(&temp_work_dir)
        .output()
        .map_err(|e| format!("Failed to init work repo: {e}"))?;

    if !init_work_output.status.success() {
        return Err(format!(
            "Git init work failed: {}",
            String::from_utf8_lossy(&init_work_output.stderr)
        ));
    }

    let add_remote_output = Command::new("git")
        .args(["remote", "add", "original", original_repo])
        .current_dir(&temp_work_dir)
        .output()
        .map_err(|e| format!("Failed to add original remote: {e}"))?;

    if !add_remote_output.status.success() {
        return Err(format!(
            "Git add remote failed: {}",
            String::from_utf8_lossy(&add_remote_output.stderr)
        ));
    }

    let fetch_output = Command::new("git")
        .args(["fetch", "original"])
        .current_dir(&temp_work_dir)
        .output()
        .map_err(|e| format!("Failed to fetch from original: {e}"))?;

    if !fetch_output.status.success() {
        return Err(format!(
            "Git fetch failed: {}",
            String::from_utf8_lossy(&fetch_output.stderr)
        ));
    }

    for (index, commit_hash) in original_commits.iter().enumerate() {
        info!("Processing commit {}/{}: {}", index + 1, original_commits.len(), commit_hash);

        let commit_info = GitOperations::get_commit_info(original_repo, commit_hash)?;

        let _ = GitOperations::cherry_pick_commit(&temp_work_dir, commit_hash);

        apply_filtering_to_directory(&temp_work_dir, role_config)?;

        let add_output = Command::new("git")
            .args(["add", "."])
            .current_dir(&temp_work_dir)
            .output()
            .map_err(|e| format!("Failed to add files: {e}"))?;

        if !add_output.status.success() {
            return Err(format!(
                "Git add failed: {}",
                String::from_utf8_lossy(&add_output.stderr)
            ));
        }

        let commit_msg = format!(
            "Orig_message: {}\n\ncommit-hash: {}",
            commit_info.message,
            commit_hash
        );

        match GitOperations::create_commit(&temp_work_dir, &commit_msg, &commit_info) {
            Ok(_) => {}
            Err(e) if e.contains("nothing to commit") => continue,
            Err(e) => {
                return Err(format!("Failed to create filtered commit for {commit_hash}: {e}"));
            }
        }
    }

    let add_persistent_remote_output = Command::new("git")
        .args(["remote", "add", "persistent", persistent_repo_path])
        .current_dir(&temp_work_dir)
        .output()
        .map_err(|e| format!("Failed to add persistent remote: {e}"))?;

    if !add_persistent_remote_output.status.success() {
        return Err(format!(
            "Git add persistent remote failed: {}",
            String::from_utf8_lossy(&add_persistent_remote_output.stderr)
        ));
    }

    let push_output = Command::new("git")
        .args(["push", "persistent", "master"])
        .current_dir(&temp_work_dir)
        .output()
        .map_err(|e| format!("Failed to push to persistent repo: {e}"))?;

    if !push_output.status.success() {
        return Err(format!(
            "Git push failed: {}",
            String::from_utf8_lossy(&push_output.stderr)
        ));
    }

    let _ = std::fs::remove_dir_all(&temp_work_dir);

    let _ = Command::new("chown")
        .args(["-R", "git:git", persistent_repo_path])
        .output();

    let _ = Command::new("git")
        .args(["config", "--global", "--add", "safe.directory", persistent_repo_path])
        .output();

    info!("Filtered repo ready: {}", persistent_repo_path);
    Ok(())
}

pub fn create_persistent_filtered_repo(
    original_repo: &str,
    persistent_repo_path: &str,
    role_config: &RoleConfig,
) -> Result<(), String> {
    create_persistent_filtered_repo_with_trailers(original_repo, persistent_repo_path, role_config)
}

fn apply_filtering_to_directory(work_dir: &str, role_config: &RoleConfig) -> Result<(), String> {
    use std::process::Command;

    for file in &role_config.exclude_files {
        let file_path = format!("{work_dir}/{file}");
        if std::path::Path::new(&file_path).exists() {
            let _ = std::fs::remove_file(&file_path);
        }
    }

    for path in &role_config.exclude_paths {
        let dir_path = format!("{work_dir}/{path}");
        if std::path::Path::new(&dir_path).exists() {
            let _ = std::fs::remove_dir_all(&dir_path);
        }
    }

    for pattern in &role_config.exclude_patterns {
        if pattern.contains("*") {
            let find_output = Command::new("find")
                .args([work_dir, "-name", pattern, "-type", "f"])
                .output();

            if let Ok(output) = find_output {
                if output.status.success() {
                    let files_to_remove = String::from_utf8_lossy(&output.stdout);
                    for file_path in files_to_remove.lines() {
                        if !file_path.is_empty() {
                            let _ = std::fs::remove_file(file_path);
                        }
                    }
                }
            }
        } else {
            let file_path = format!("{work_dir}/{pattern}");
            if std::path::Path::new(&file_path).exists() {
                let _ = std::fs::remove_file(&file_path);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn create_test_role_config() -> RoleConfig {
        RoleConfig {
            exclude_files: vec!["secret.txt".to_string(), "config.key".to_string()],
            exclude_patterns: vec!["*.secret".to_string(), "*.key".to_string()],
            exclude_paths: vec!["private/".to_string(), "secrets/".to_string()],
            description: Some("Test role with exclusions".to_string()),
        }
    }

    fn create_empty_role_config() -> RoleConfig {
        RoleConfig {
            exclude_files: vec![],
            exclude_patterns: vec![],
            exclude_paths: vec![],
            description: Some("Full access role".to_string()),
        }
    }

    #[test]
    fn test_apply_filtering_to_directory_with_files() {
        let temp_dir = "/tmp/test_filtering_files";
        let _ = fs::remove_dir_all(temp_dir);
        fs::create_dir_all(temp_dir).expect("Failed to create temp dir");

        fs::write(format!("{}/secret.txt", temp_dir), "secret content").expect("Failed to write secret.txt");
        fs::write(format!("{}/public.txt", temp_dir), "public content").expect("Failed to write public.txt");
        fs::write(format!("{}/test.secret", temp_dir), "secret pattern").expect("Failed to write test.secret");
        fs::write(format!("{}/config.key", temp_dir), "key content").expect("Failed to write config.key");

        let role_config = create_test_role_config();
        let result = apply_filtering_to_directory(temp_dir, &role_config);

        assert!(result.is_ok());

        assert!(!std::path::Path::new(&format!("{}/secret.txt", temp_dir)).exists());
        assert!(!std::path::Path::new(&format!("{}/config.key", temp_dir)).exists());
        assert!(!std::path::Path::new(&format!("{}/test.secret", temp_dir)).exists());

        assert!(std::path::Path::new(&format!("{}/public.txt", temp_dir)).exists());

        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_apply_filtering_to_directory_with_paths() {
        let temp_dir = "/tmp/test_filtering_paths";
        let _ = fs::remove_dir_all(temp_dir);
        fs::create_dir_all(temp_dir).expect("Failed to create temp dir");

        fs::create_dir_all(format!("{}/private", temp_dir)).expect("Failed to create private dir");
        fs::create_dir_all(format!("{}/secrets", temp_dir)).expect("Failed to create secrets dir");
        fs::create_dir_all(format!("{}/public", temp_dir)).expect("Failed to create public dir");

        fs::write(format!("{}/private/secret.txt", temp_dir), "private content").expect("Failed to write private file");
        fs::write(format!("{}/secrets/key.txt", temp_dir), "secret key").expect("Failed to write secret file");
        fs::write(format!("{}/public/readme.txt", temp_dir), "public readme").expect("Failed to write public file");

        let role_config = create_test_role_config();
        let result = apply_filtering_to_directory(temp_dir, &role_config);

        assert!(result.is_ok());

        assert!(!std::path::Path::new(&format!("{}/private", temp_dir)).exists());
        assert!(!std::path::Path::new(&format!("{}/secrets", temp_dir)).exists());

        assert!(std::path::Path::new(&format!("{}/public", temp_dir)).exists());
        assert!(std::path::Path::new(&format!("{}/public/readme.txt", temp_dir)).exists());

        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_apply_filtering_empty_config() {
        let temp_dir = "/tmp/test_filtering_empty";
        let _ = fs::remove_dir_all(temp_dir);
        fs::create_dir_all(temp_dir).expect("Failed to create temp dir");

        fs::write(format!("{}/file1.txt", temp_dir), "content1").expect("Failed to write file1");
        fs::write(format!("{}/file2.secret", temp_dir), "content2").expect("Failed to write file2");

        let role_config = create_empty_role_config();
        let result = apply_filtering_to_directory(temp_dir, &role_config);

        assert!(result.is_ok());

        assert!(std::path::Path::new(&format!("{}/file1.txt", temp_dir)).exists());
        assert!(std::path::Path::new(&format!("{}/file2.secret", temp_dir)).exists());

        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_apply_filtering_nonexistent_files() {
        let temp_dir = "/tmp/test_filtering_nonexistent";
        let _ = fs::remove_dir_all(temp_dir);
        fs::create_dir_all(temp_dir).expect("Failed to create temp dir");

        let role_config = create_test_role_config();
        let result = apply_filtering_to_directory(temp_dir, &role_config);

        assert!(result.is_ok());

        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_role_config_creation() {
        let config = create_test_role_config();

        assert_eq!(config.exclude_files.len(), 2);
        assert!(config.exclude_files.contains(&"secret.txt".to_string()));
        assert!(config.exclude_files.contains(&"config.key".to_string()));

        assert_eq!(config.exclude_patterns.len(), 2);
        assert!(config.exclude_patterns.contains(&"*.secret".to_string()));
        assert!(config.exclude_patterns.contains(&"*.key".to_string()));

        assert_eq!(config.exclude_paths.len(), 2);
        assert!(config.exclude_paths.contains(&"private/".to_string()));
        assert!(config.exclude_paths.contains(&"secrets/".to_string()));

        assert_eq!(config.description, Some("Test role with exclusions".to_string()));
    }

    #[test]
    fn test_empty_role_config_creation() {
        let config = create_empty_role_config();

        assert_eq!(config.exclude_files.len(), 0);
        assert_eq!(config.exclude_patterns.len(), 0);
        assert_eq!(config.exclude_paths.len(), 0);
        assert_eq!(config.description, Some("Full access role".to_string()));
    }
}

