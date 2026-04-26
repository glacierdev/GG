use std::collections::HashSet;
use gg_git::GitOperations;

pub struct ChangeDetector;

impl ChangeDetector {
    pub fn detect_changes(
        original_path: &str,
        stored_commits: &[String]
    ) -> Result<ChangeInfo, String> {
        let current_commits = GitOperations::get_all_commits(original_path)?;

        if current_commits == stored_commits {
            return Ok(ChangeInfo {
                has_changes: false,
                new_commits: Vec::new(),
                is_force_push: false,
            });
        }

        let new_commits = Self::calculate_new_commits(&current_commits, stored_commits, original_path)?;
        let is_force_push = Self::is_force_push(&current_commits, stored_commits);

        Ok(ChangeInfo {
            has_changes: !new_commits.is_empty(),
            new_commits,
            is_force_push,
        })
    }

    pub fn calculate_commits_to_process(
        original_commits: &[String],
        filtered_commits: &[String]
    ) -> Vec<String> {
        let filtered_set: HashSet<_> = filtered_commits.iter().collect();
        original_commits.iter()
            .filter(|commit| !filtered_set.contains(commit))
            .cloned()
            .collect()
    }

    fn calculate_new_commits(
        current_commits: &[String],
        stored_commits: &[String],
        repo_path: &str
    ) -> Result<Vec<String>, String> {
        if current_commits.len() > stored_commits.len() {
            let stored_len = stored_commits.len();
            let existing_part = &current_commits[..stored_len];
            let potential_new = &current_commits[stored_len..];

            if existing_part == stored_commits {
                return Ok(potential_new.to_vec());
            }
        }

        let common_commits = Self::find_common_commits(current_commits, stored_commits);

        if common_commits.is_empty() {
            tracing::warn!("No common commits found for repo: {} - treating all as new", repo_path);
            return Ok(current_commits.to_vec());
        }

        let last_common_idx = current_commits.iter()
            .rposition(|c| common_commits.contains(c))
            .unwrap_or(0);

        Ok(current_commits[last_common_idx + 1..].to_vec())
    }

    fn find_common_commits(current: &[String], stored: &[String]) -> Vec<String> {
        let stored_set: HashSet<_> = stored.iter().collect();
        current.iter()
            .filter(|commit| stored_set.contains(commit))
            .cloned()
            .collect()
    }

    fn is_force_push(current_commits: &[String], stored_commits: &[String]) -> bool {
        if current_commits.len() < stored_commits.len() {
            return true;
        }

        if current_commits.len() > stored_commits.len() {
            let stored_len = stored_commits.len();
            let existing_part = &current_commits[..stored_len];
            return existing_part != stored_commits;
        }

        current_commits != stored_commits
    }
}

#[derive(Debug, Clone)]
pub struct ChangeInfo {
    pub has_changes: bool,
    pub new_commits: Vec<String>,
    pub is_force_push: bool,
}
