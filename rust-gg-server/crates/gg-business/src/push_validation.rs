use gg_git::GitOperations;
use gg_storage::RoleConfig;
use glob::Pattern;

pub struct PushValidator;

#[derive(Debug)]
pub struct ValidationResult {
    pub is_valid: bool,
    pub excluded_files: Vec<String>,
    pub violating_commits: Vec<String>,
}

impl PushValidator {
    pub fn validate_push_commits(
        repo_path: &str,
        commits: &[String],
        role_config: &RoleConfig,
    ) -> Result<ValidationResult, String> {
        let mut excluded_files = Vec::new();
        let mut violating_commits = Vec::new();

        for commit_hash in commits {
            let commit_files = GitOperations::get_commit_files(repo_path, commit_hash)?;
            let violations = Self::check_files_against_exclusions(&commit_files, role_config);

            if !violations.is_empty() {
                violating_commits.push(commit_hash.clone());
                excluded_files.extend(violations);
            }
        }

        excluded_files.sort();
        excluded_files.dedup();

        Ok(ValidationResult {
            is_valid: excluded_files.is_empty(),
            excluded_files,
            violating_commits,
        })
    }

    fn check_files_against_exclusions(
        files: &[String],
        role_config: &RoleConfig,
    ) -> Vec<String> {
        let mut violations = Vec::new();

        for file_path in files {
            if role_config.exclude_files.contains(file_path) {
                violations.push(file_path.clone());
                continue;
            }

            for pattern_str in &role_config.exclude_patterns {
                if let Ok(pattern) = Pattern::new(pattern_str) {
                    if pattern.matches(file_path) {
                        violations.push(file_path.clone());
                        break;
                    }
                }
            }

            for excluded_path in &role_config.exclude_paths {
                if file_path.starts_with(excluded_path) {
                    violations.push(file_path.clone());
                    break;
                }
            }
        }

        violations
    }

    pub fn format_violation_message(
        result: &ValidationResult,
        detailed_info: bool,
    ) -> String {
        if !detailed_info {
            return "Push required".to_string();
        }

        if result.violating_commits.len() == 1 {
            format!(
                "Commit {} contains excluded content: {}",
                &result.violating_commits[0][..8],
                result.excluded_files.join(", ")
            )
        } else {
            format!(
                "Commits {} contain excluded content: {}",
                result.violating_commits.iter()
                    .map(|h| &h[..8])
                    .collect::<Vec<_>>()
                    .join(", "),
                result.excluded_files.join(", ")
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gg_storage::RoleConfig;
    
    #[test]
    fn test_validation_message_format_single_commit() {
        let result = ValidationResult {
            is_valid: false,
            excluded_files: vec!["image2.png".to_string(), "secret.key".to_string()],
            violating_commits: vec!["abc1234567890".to_string()],
        };

        let message = PushValidator::format_violation_message(&result, true);
        assert!(message.contains("Commit abc12345"));
        assert!(message.contains("image2.png, secret.key"));

        let message_minimal = PushValidator::format_violation_message(&result, false);
        assert_eq!(message_minimal, "Push required");
    }

    #[test]
    fn test_validation_message_format_multiple_commits() {
        let result = ValidationResult {
            is_valid: false,
            excluded_files: vec!["secret.txt".to_string()],
            violating_commits: vec!["abc1234567890".to_string(), "def0987654321".to_string()],
        };

        let message = PushValidator::format_violation_message(&result, true);
        assert!(message.contains("Commits abc12345, def09876"));
        assert!(message.contains("secret.txt"));

        let message_minimal = PushValidator::format_violation_message(&result, false);
        assert_eq!(message_minimal, "Push required");
    }
    
    #[test]
    fn test_check_files_against_exclusions_exact_match() {
        let role_config = RoleConfig {
            exclude_files: vec!["secret.txt".to_string()],
            exclude_patterns: vec![],
            exclude_paths: vec![],
            description: None,
        };

        let files = vec!["allowed.txt".to_string(), "secret.txt".to_string()];
        let violations = PushValidator::check_files_against_exclusions(&files, &role_config);

        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0], "secret.txt");
    }

    #[test]
    fn test_check_files_against_exclusions_pattern_match() {
        let role_config = RoleConfig {
            exclude_files: vec![],
            exclude_patterns: vec!["*.key".to_string(), "*.secret".to_string()],
            exclude_paths: vec![],
            description: None,
        };

        let files = vec!["config.key".to_string(), "data.secret".to_string(), "allowed.txt".to_string()];
        let violations = PushValidator::check_files_against_exclusions(&files, &role_config);

        assert_eq!(violations.len(), 2);
        assert!(violations.contains(&"config.key".to_string()));
        assert!(violations.contains(&"data.secret".to_string()));
    }

    #[test]
    fn test_check_files_against_exclusions_path_match() {
        let role_config = RoleConfig {
            exclude_files: vec![],
            exclude_patterns: vec![],
            exclude_paths: vec!["private/".to_string(), "folder1".to_string()],
            description: None,
        };

        let files = vec!["private/secret.txt".to_string(), "folder1/data.txt".to_string(), "public/file.txt".to_string()];
        let violations = PushValidator::check_files_against_exclusions(&files, &role_config);

        assert_eq!(violations.len(), 2);
        assert!(violations.contains(&"private/secret.txt".to_string()));
        assert!(violations.contains(&"folder1/data.txt".to_string()));
    }
}
