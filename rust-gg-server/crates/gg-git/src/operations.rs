use std::process::Command;

pub struct GitOperations;

impl GitOperations {
    pub fn execute_command(args: &[&str], work_dir: Option<&str>) -> Result<String, String> {
        let mut cmd = Command::new("git");
        cmd.args(args);

        if let Some(dir) = work_dir {
            cmd.current_dir(dir);
        }

        let output = cmd.output()
            .map_err(|e| format!("Failed to execute git command: {e}"))?;

        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("Git command failed: {stderr}"))
        }
    }

    pub fn get_commit_info(repo_path: &str, commit_hash: &str) -> Result<CommitInfo, String> {
        let output = Command::new("git")
            .args(["log", "--format=%an|%ae|%s", "-n", "1", commit_hash])
            .current_dir(repo_path)
            .output()
            .map_err(|e| format!("Failed to get commit info: {e}"))?;

        if !output.status.success() {
            return Ok(CommitInfo {
                hash: commit_hash.to_string(),
                author_name: "GG Filter".to_string(),
                author_email: "filter@gg.local".to_string(),
                message: format!("Cherry-picked: {commit_hash}"),
            });
        }

        let commit_info = String::from_utf8_lossy(&output.stdout);
        let parts: Vec<&str> = commit_info.trim().split('|').collect();

        if parts.len() >= 3 {
            Ok(CommitInfo {
                hash: commit_hash.to_string(),
                author_name: parts[0].to_string(),
                author_email: parts[1].to_string(),
                message: parts[2].to_string(),
            })
        } else {
            Ok(CommitInfo {
                hash: commit_hash.to_string(),
                author_name: "GG Filter".to_string(),
                author_email: "filter@gg.local".to_string(),
                message: format!("Cherry-picked: {commit_hash}"),
            })
        }
    }

    pub fn get_all_commits(repo_path: &str) -> Result<Vec<String>, String> {
        let output = Command::new("git")
            .args(["log", "--reverse", "--pretty=format:%H"])
            .current_dir(repo_path)
            .output()
            .map_err(|e| format!("Failed to execute git log: {e}"))?;

        if output.status.success() {
            let commits_str = String::from_utf8_lossy(&output.stdout);
            let commits: Vec<String> = commits_str
                .lines()
                .filter(|line| !line.trim().is_empty())
                .map(|line| line.trim().to_string())
                .collect();
            Ok(commits)
        } else {
            let error = String::from_utf8_lossy(&output.stderr);
            if error.contains("does not have any commits yet") {
                Ok(Vec::new())
            } else {
                Err(format!("Git log failed: {error}"))
            }
        }
    }

    pub fn cherry_pick_commit(work_dir: &str, commit_hash: &str) -> Result<(), String> {
        let output = Command::new("git")
            .args(["cherry-pick", commit_hash, "--no-commit"])
            .current_dir(work_dir)
            .output()
            .map_err(|e| format!("Failed to cherry-pick commit: {e}"))?;

        if !output.status.success() {
            let _ = Command::new("git")
                .args(["cherry-pick", "--abort"])
                .current_dir(work_dir)
                .output();
            return Err("Cherry-pick conflict".to_string());
        }
        Ok(())
    }

    pub fn create_commit(work_dir: &str, message: &str, author: &CommitInfo) -> Result<String, String> {
        let output = Command::new("git")
            .args(["commit", "-m", message])
            .env("GIT_AUTHOR_NAME", &author.author_name)
            .env("GIT_AUTHOR_EMAIL", &author.author_email)
            .env("GIT_COMMITTER_NAME", "GG Filter")
            .env("GIT_COMMITTER_EMAIL", "filter@gg.local")
            .current_dir(work_dir)
            .output()
            .map_err(|e| format!("Failed to commit: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Commit failed: {stderr}"));
        }

        let hash_output = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(work_dir)
            .output()
            .map_err(|e| format!("Failed to get commit hash: {e}"))?;

        Ok(String::from_utf8_lossy(&hash_output.stdout).trim().to_string())
    }

    pub fn is_empty_commit(work_dir: &str) -> Result<bool, String> {
        let output = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(work_dir)
            .output()
            .map_err(|e| format!("Failed to check git status: {e}"))?;

        Ok(String::from_utf8_lossy(&output.stdout).trim().is_empty())
    }

    pub fn get_commit_files(repo_path: &str, commit_hash: &str) -> Result<Vec<String>, String> {
        let output = Command::new("git")
            .args(["show", "--name-only", "--pretty=format:", commit_hash])
            .current_dir(repo_path)
            .output()
            .map_err(|e| format!("Failed to get commit files: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Git show failed: {stderr}"));
        }

        let files_str = String::from_utf8_lossy(&output.stdout);
        let files: Vec<String> = files_str
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.trim().to_string())
            .collect();

        Ok(files)
    }

    pub fn get_push_commits(repo_path: &str, ref_from: &str, ref_to: &str) -> Result<Vec<String>, String> {
        let range = if ref_from == "0000000000000000000000000000000000000000" {
            ref_to.to_string()
        } else {
            format!("{ref_from}..{ref_to}")
        };

        let output = Command::new("git")
            .args(["rev-list", "--reverse", &range])
            .current_dir(repo_path)
            .output()
            .map_err(|e| format!("Failed to get push commits: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Git rev-list failed: {stderr}"));
        }

        let commits_str = String::from_utf8_lossy(&output.stdout);
        let commits: Vec<String> = commits_str
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.trim().to_string())
            .collect();

        Ok(commits)
    }
}

#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub hash: String,
    pub author_name: String,
    pub author_email: String,
    pub message: String,
}

pub fn execute_git_command(
    args: &[&str],
    work_dir: &str,
    error_msg: &str
) -> Result<(), String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(work_dir)
        .output()
        .map_err(|e| format!("{error_msg}: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{error_msg}: {stderr}"));
    }
    Ok(())
}

pub fn get_commit_info(original_path: &str, commit_hash: &str) -> Result<(String, String, String), String> {
    let commit_info = GitOperations::get_commit_info(original_path, commit_hash)?;
    Ok((commit_info.author_name, commit_info.author_email, commit_info.message))
}

pub fn get_all_git_commits(repo_path: &str) -> Result<Vec<String>, String> {
    GitOperations::get_all_commits(repo_path)
}
