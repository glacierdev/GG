use crate::{AuthCheckResponse, UserManager};
use std::sync::{Arc, Mutex};
use tracing::debug;

pub struct AuthClient {
    user_manager: Arc<Mutex<UserManager>>,
}

impl AuthClient {
    pub fn new(user_manager: Arc<Mutex<UserManager>>) -> Self {
        Self {
            user_manager,
        }
    }

    pub async fn check_authentication(&self, ssh_key: &str) -> Result<AuthCheckResponse, String> {
        let key_preview = if ssh_key.len() > 60 { &ssh_key[..60] } else { ssh_key };
        debug!("Checking authentication for SSH key: {}", key_preview);

        let auth_result = {
            let manager = self.user_manager.lock().unwrap();
            manager.authenticate(ssh_key)
        };

        Ok(auth_result.to_response())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::UserManager;

    fn create_test_setup() -> (AuthClient, Arc<Mutex<UserManager>>) {
        let user_manager = Arc::new(Mutex::new(UserManager::new(vec![
            "test_role1".to_string(),
            "test_role2".to_string(),
        ])));
        let auth_client = AuthClient::new(user_manager.clone());
        (auth_client, user_manager)
    }

    fn valid_ssh_key() -> String {
        "ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABgQC7vbqajDhA test@example.com".to_string()
    }


    #[tokio::test]
    async fn test_check_authentication_success() {
        let (auth_client, user_manager) = create_test_setup();
        let key = valid_ssh_key();

        {
            let mut manager = user_manager.lock().unwrap();
            let _ = manager.add_user(key.clone(), "test_role1".to_string());
        }

        let result = auth_client.check_authentication(&key).await;
        assert!(result.is_ok());

        let response = result.unwrap();
        assert!(response.is_authenticated);
        assert_eq!(response.role, Some("test_role1".to_string()));
        assert_eq!(response.message, "Authentication successful");
    }

    #[tokio::test]
    async fn test_check_authentication_not_found() {
        let (auth_client, _) = create_test_setup();
        let key = valid_ssh_key();

        let result = auth_client.check_authentication(&key).await;
        assert!(result.is_ok());

        let response = result.unwrap();
        assert!(!response.is_authenticated);
        assert_eq!(response.role, None);
        assert_eq!(response.message, "SSH key not found in whitelist");
    }

    #[tokio::test]
    async fn test_check_authentication_invalid_key() {
        let (auth_client, _) = create_test_setup();
        let invalid_key = "invalid-key-format";

        let result = auth_client.check_authentication(invalid_key).await;
        assert!(result.is_ok());

        let response = result.unwrap();
        assert!(!response.is_authenticated);
        assert_eq!(response.role, None);
        assert_eq!(response.message, "Invalid SSH key format");
    }

    #[tokio::test]
    async fn test_check_authentication_multiple_users() {
        let (auth_client, user_manager) = create_test_setup();
        let key1 = valid_ssh_key();
        let key2 = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI test2@example.com".to_string();

        {
            let mut manager = user_manager.lock().unwrap();
            let _ = manager.add_user(key1.clone(), "test_role1".to_string());
            let _ = manager.add_user(key2.clone(), "test_role2".to_string());
        }

        let result1 = auth_client.check_authentication(&key1).await;
        assert!(result1.is_ok());
        let response1 = result1.unwrap();
        assert!(response1.is_authenticated);
        assert_eq!(response1.role, Some("test_role1".to_string()));

        let result2 = auth_client.check_authentication(&key2).await;
        assert!(result2.is_ok());
        let response2 = result2.unwrap();
        assert!(response2.is_authenticated);
        assert_eq!(response2.role, Some("test_role2".to_string()));
    }

    #[tokio::test]
    async fn test_long_ssh_key_preview() {
        let (auth_client, _) = create_test_setup();
        let long_key = format!("ssh-rsa {}", "A".repeat(100));

        let result = auth_client.check_authentication(&long_key).await;
        assert!(result.is_ok());

        let response = result.unwrap();
        assert!(!response.is_authenticated);
    }
}
