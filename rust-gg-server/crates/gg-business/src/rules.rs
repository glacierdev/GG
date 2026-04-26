use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use gg_storage::{Repository, RoleConfig};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rules {
    pub version: String,
    pub repositories: HashMap<String, Repository>,
}

impl Rules {
    pub fn load() -> Result<Self, String> {
        let content = std::fs::read_to_string("/app/rules.json")
            .map_err(|e| format!("Failed to read rules.json: {e}"))?;

        serde_json::from_str(&content)
            .map_err(|e| format!("Failed to parse rules.json: {e}"))
    }

    pub fn save(&self) -> Result<(), String> {
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize rules: {e}"))?;

        std::fs::write("/app/rules.json", content)
            .map_err(|e| format!("Failed to write rules.json: {e}"))
    }

    pub fn get_role_config(&self, repo_path: &str, role: &str) -> Result<&RoleConfig, String> {
        let repository = self.repositories.get(repo_path)
            .ok_or_else(|| format!("Repository '{repo_path}' not found"))?;

        repository.roles.get(role)
            .ok_or_else(|| format!("Role '{role}' not found for repository '{repo_path}'"))
    }

    pub fn extract_all_roles(&self) -> Vec<String> {
        let mut roles = std::collections::HashSet::new();

        for repository in self.repositories.values() {
            for role_name in repository.roles.keys() {
                roles.insert(role_name.clone());
            }
        }

        let mut sorted_roles: Vec<String> = roles.into_iter().collect();
        sorted_roles.sort();
        sorted_roles
    }

    pub fn load_or_empty() -> Result<Self, String> {
        match Self::load() {
            Ok(rules) => Ok(rules),
            Err(e) if e.contains("No such file or directory") => {
                tracing::warn!("rules.json not found, starting with empty rules");
                Ok(Rules {
                    version: "1.0".to_string(),
                    repositories: std::collections::HashMap::new(),
                })
            }
            Err(e) => Err(e),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct RulesUploadRequest {
    pub version: String,
    pub repositories: HashMap<String, Repository>,
}

#[derive(Debug, Serialize)]
pub struct RulesUploadResponse {
    pub status: String,
    pub message: String,
    pub repositories_updated: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_rules() -> Rules {
        let mut repositories = HashMap::new();
        
        let mut roles = HashMap::new();
        roles.insert("test_role1".to_string(), RoleConfig {
            exclude_files: vec![],
            exclude_patterns: vec![],
            exclude_paths: vec![],
            description: Some("Full access role".to_string()),
        });
        roles.insert("test_role2".to_string(), RoleConfig {
            exclude_files: vec!["secret.txt".to_string()],
            exclude_patterns: vec!["*.key".to_string()],
            exclude_paths: vec!["private/".to_string()],
            description: Some("Limited access role".to_string()),
        });
        
        repositories.insert("/srv/git/repo.git".to_string(), Repository {
            description: Some("Test repository".to_string()),
            roles,
        });
        
        Rules {
            version: "1.0".to_string(),
            repositories,
        }
    }

    #[test]
    fn test_rules_creation() {
        let rules = create_test_rules();
        assert_eq!(rules.version, "1.0");
        assert_eq!(rules.repositories.len(), 1);
        assert!(rules.repositories.contains_key("/srv/git/repo.git"));
    }

    #[test]
    fn test_get_role_config_success() {
        let rules = create_test_rules();
        let result = rules.get_role_config("/srv/git/repo.git", "test_role1");
        
        assert!(result.is_ok());
        let config = result.unwrap();
        assert_eq!(config.exclude_files.len(), 0);
        assert_eq!(config.description, Some("Full access role".to_string()));
    }

    #[test]
    fn test_get_role_config_limited_role() {
        let rules = create_test_rules();
        let result = rules.get_role_config("/srv/git/repo.git", "test_role2");
        
        assert!(result.is_ok());
        let config = result.unwrap();
        assert_eq!(config.exclude_files, vec!["secret.txt".to_string()]);
        assert_eq!(config.exclude_patterns, vec!["*.key".to_string()]);
        assert_eq!(config.exclude_paths, vec!["private/".to_string()]);
    }

    #[test]
    fn test_get_role_config_repository_not_found() {
        let rules = create_test_rules();
        let result = rules.get_role_config("/nonexistent/repo.git", "test_role1");
        
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Repository '/nonexistent/repo.git' not found"));
    }

    #[test]
    fn test_get_role_config_role_not_found() {
        let rules = create_test_rules();
        let result = rules.get_role_config("/srv/git/repo.git", "nonexistent_role");
        
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Role 'nonexistent_role' not found"));
    }

    #[test]
    fn test_rules_serialization() {
        let rules = create_test_rules();
        let json = serde_json::to_string(&rules).expect("Failed to serialize rules");

        let deserialized: Rules = serde_json::from_str(&json).expect("Failed to deserialize rules");
        assert_eq!(deserialized.version, rules.version);
        assert_eq!(deserialized.repositories.len(), rules.repositories.len());
    }

    #[test]
    fn test_rules_upload_request_deserialization() {
        let json = r#"{
            "version": "1.0",
            "repositories": {
                "/srv/git/test.git": {
                    "description": "Test repo",
                    "roles": {
                        "test_role1": {
                            "exclude_files": ["secret.txt"],
                            "exclude_patterns": ["*.key"],
                            "exclude_paths": ["private/"],
                            "description": "Test role"
                        }
                    }
                }
            }
        }"#;
        
        let request: RulesUploadRequest = serde_json::from_str(json).expect("Failed to parse request");
        assert_eq!(request.version, "1.0");
        assert_eq!(request.repositories.len(), 1);
    }

    #[test]
    fn test_rules_upload_response_serialization() {
        let response = RulesUploadResponse {
            status: "success".to_string(),
            message: "Rules updated successfully".to_string(),
            repositories_updated: 1,
        };
        
        let json = serde_json::to_string(&response).expect("Failed to serialize response");
        assert!(json.contains("success"));
        assert!(json.contains("repositories_updated"));
    }
}
