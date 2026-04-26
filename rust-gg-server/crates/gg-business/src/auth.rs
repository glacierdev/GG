use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct User {
    pub key: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuthStatus {
    Authenticated(String),
    NotFound,
    InvalidKey,
}

impl AuthStatus {
    pub fn to_response(&self) -> AuthCheckResponse {
        match self {
            AuthStatus::Authenticated(role) => AuthCheckResponse {
                is_authenticated: true,
                role: Some(role.clone()),
                message: "Authentication successful".to_string(),
            },
            AuthStatus::NotFound => AuthCheckResponse {
                is_authenticated: false,
                role: None,
                message: "SSH key not found in whitelist".to_string(),
            },
            AuthStatus::InvalidKey => AuthCheckResponse {
                is_authenticated: false,
                role: None,
                message: "Invalid SSH key format".to_string(),
            },
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WhitelistAddRequest {
    pub ssh_key: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
pub struct AddUserResponse {
    pub status: String,
    pub message: String,
    pub role: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateRoleRequest {
    pub ssh_key: String,
    pub new_role: String,
}

#[derive(Debug, Serialize)]
pub struct UpdateRoleResponse {
    pub status: String,
    pub message: String,
    pub old_role: Option<String>,
    pub new_role: String,
}

#[derive(Debug, Serialize)]
pub struct WhitelistResponse {
    pub users: Vec<UserInfo>,
    pub stats: UserStats,
}

#[derive(Debug, Serialize)]
pub struct UserInfo {
    pub role: String,
    pub key_preview: String,
}

#[derive(Debug, Serialize)]
pub struct UserStats {
    pub total_users: usize,
    pub role_counts: std::collections::HashMap<String, usize>,
    pub supported_roles: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AuthCheckRequest {
    pub ssh_key: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AuthCheckResponse {
    pub is_authenticated: bool,
    pub role: Option<String>,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct HelloRequest {
    pub command: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct AuthRequest {
    pub auth: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub status: String,
    pub message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn test_auth_status_authenticated_response() {
        let status = AuthStatus::Authenticated("test_role1".to_string());
        let response = status.to_response();
        
        assert!(response.is_authenticated);
        assert_eq!(response.role, Some("test_role1".to_string()));
        assert_eq!(response.message, "Authentication successful");
    }

    #[test]
    fn test_auth_status_not_found_response() {
        let status = AuthStatus::NotFound;
        let response = status.to_response();
        
        assert!(!response.is_authenticated);
        assert_eq!(response.role, None);
        assert_eq!(response.message, "SSH key not found in whitelist");
    }

    #[test]
    fn test_auth_status_invalid_key_response() {
        let status = AuthStatus::InvalidKey;
        let response = status.to_response();
        
        assert!(!response.is_authenticated);
        assert_eq!(response.role, None);
        assert_eq!(response.message, "Invalid SSH key format");
    }





    #[test]
    fn test_whitelist_response_serialization() {
        let users = vec![
            UserInfo {
                role: "test_role1".to_string(),
                key_preview: "ssh-rsa AAAAB3NzaC1yc2E...".to_string(),
            },
            UserInfo {
                role: "test_role2".to_string(),
                key_preview: "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5...".to_string(),
            },
        ];
        
        let mut role_counts = std::collections::HashMap::new();
        role_counts.insert("test_role1".to_string(), 1);
        role_counts.insert("test_role2".to_string(), 1);
        
        let stats = UserStats {
            total_users: 2,
            role_counts,
            supported_roles: vec!["test_role1".to_string(), "test_role2".to_string()],
        };
        
        let response = WhitelistResponse { users, stats };
        let json = serde_json::to_string(&response).expect("Failed to serialize");
        
        assert!(json.contains("test_role1"));
        assert!(json.contains("test_role2"));
        assert!(json.contains("total_users"));
    }



    #[test]
    fn test_hello_request_deserialization() {
        let json = r#"{"command": "git-upload-pack /srv/git/repo.git"}"#;
        let request: HelloRequest = serde_json::from_str(json).expect("Failed to deserialize");
        
        assert_eq!(request.command, "git-upload-pack /srv/git/repo.git");
    }



    #[test]
    fn test_user_stats_creation() {
        let mut role_counts = std::collections::HashMap::new();
        role_counts.insert("test_role1".to_string(), 3);
        role_counts.insert("test_role2".to_string(), 2);
        
        let stats = UserStats {
            total_users: 5,
            role_counts: role_counts.clone(),
            supported_roles: vec!["test_role1".to_string(), "test_role2".to_string()],
        };
        
        assert_eq!(stats.total_users, 5);
        assert_eq!(*stats.role_counts.get("test_role1").unwrap(), 3);
        assert_eq!(*stats.role_counts.get("test_role2").unwrap(), 2);
    }

    #[test]
    fn test_user_info_creation() {
        let user_info = UserInfo {
            role: "test_role1".to_string(),
            key_preview: "ssh-rsa AAAAB3NzaC1yc2E...".to_string(),
        };
        
        assert_eq!(user_info.role, "test_role1");
        assert_eq!(user_info.key_preview, "ssh-rsa AAAAB3NzaC1yc2E...");
    }
}
