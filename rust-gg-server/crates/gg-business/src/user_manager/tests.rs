use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_manager() -> UserManager {
        UserManager::new(vec!["test_role1".to_string(), "test_role2".to_string()])
    }

    fn valid_ssh_key() -> String {
        "ssh-rsa AAAAB3NzaC1yc2EAAAADAQABAAABgQC7vbqajDhA test@example.com".to_string()
    }

    fn another_valid_ssh_key() -> String {
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI test2@example.com".to_string()
    }

    #[test]
    fn test_user_manager_creation() {
        let manager = create_test_manager();
        assert_eq!(manager.users.len(), 0);
        assert_eq!(manager.supported_roles.len(), 2);
        assert!(manager.supported_roles.contains(&"test_role1".to_string()));
        assert!(manager.supported_roles.contains(&"test_role2".to_string()));
    }

    #[test]
    fn test_add_user_valid() {
        let mut manager = create_test_manager();
        let key = valid_ssh_key();
        let result = manager.add_user(key.clone(), "test_role1".to_string());
        
        assert!(result.is_ok());
        let user = result.unwrap();
        assert_eq!(user.key, key);
        assert_eq!(user.role, "test_role1");
        assert_eq!(manager.users.len(), 1);
    }

    #[test]
    fn test_add_user_invalid_ssh_key() {
        let mut manager = create_test_manager();
        let result = manager.add_user("invalid-key".to_string(), "test_role1".to_string());
        
        assert!(result.is_err());
        assert_eq!(manager.users.len(), 0);
    }

    #[test]
    fn test_add_user_invalid_role() {
        let mut manager = create_test_manager();
        let key = valid_ssh_key();
        let result = manager.add_user(key, "invalid_role".to_string());
        
        assert!(result.is_err());
        assert_eq!(manager.users.len(), 0);
    }

    #[test]
    fn test_add_multiple_users() {
        let mut manager = create_test_manager();
        let key1 = valid_ssh_key();
        let key2 = another_valid_ssh_key();
        
        let result1 = manager.add_user(key1.clone(), "test_role1".to_string());
        let result2 = manager.add_user(key2.clone(), "test_role2".to_string());
        
        assert!(result1.is_ok());
        assert!(result2.is_ok());
        assert_eq!(manager.users.len(), 2);
    }

    #[test]
    fn test_user_uniqueness() {
        let mut manager = create_test_manager();
        let key = valid_ssh_key();

        let _ = manager.add_user(key.clone(), "test_role1".to_string());
        let _ = manager.add_user(key.clone(), "test_role1".to_string());

        assert_eq!(manager.users.len(), 1);
    }

    #[test]
    fn test_authenticate_valid_user() {
        let mut manager = create_test_manager();
        let key = valid_ssh_key();
        manager.add_user(key.clone(), "test_role1".to_string()).unwrap();
        
        let auth_result = manager.authenticate(&key);
        match auth_result {
            AuthStatus::Authenticated(role) => assert_eq!(role, "test_role1"),
            _ => panic!("Expected authenticated status"),
        }
    }

    #[test]
    fn test_authenticate_not_found() {
        let manager = create_test_manager();
        let key = valid_ssh_key();
        
        let auth_result = manager.authenticate(&key);
        assert!(matches!(auth_result, AuthStatus::NotFound));
    }

    #[test]
    fn test_authenticate_invalid_key() {
        let manager = create_test_manager();
        
        let auth_result = manager.authenticate("invalid-key");
        assert!(matches!(auth_result, AuthStatus::InvalidKey));
    }

    #[test]
    fn test_update_user_role_success() {
        let mut manager = create_test_manager();
        let key = valid_ssh_key();
        manager.add_user(key.clone(), "test_role1".to_string()).unwrap();
        
        let result = manager.update_user_role(key.clone(), "test_role2".to_string());
        assert!(result.is_ok());
        
        let auth_result = manager.authenticate(&key);
        match auth_result {
            AuthStatus::Authenticated(role) => assert_eq!(role, "test_role2"),
            _ => panic!("Expected authenticated status"),
        }
    }

    #[test]
    fn test_update_user_role_not_found() {
        let mut manager = create_test_manager();
        let key = valid_ssh_key();
        
        let result = manager.update_user_role(key, "test_role2".to_string());
        assert!(result.is_err());
    }

    #[test]
    fn test_update_user_role_invalid_role() {
        let mut manager = create_test_manager();
        let key = valid_ssh_key();
        manager.add_user(key.clone(), "test_role1".to_string()).unwrap();
        
        let result = manager.update_user_role(key, "invalid_role".to_string());
        assert!(result.is_err());
    }

    #[test]
    fn test_get_all_users() {
        let mut manager = create_test_manager();
        let key1 = valid_ssh_key();
        let key2 = another_valid_ssh_key();
        
        manager.add_user(key1, "test_role1".to_string()).unwrap();
        manager.add_user(key2, "test_role2".to_string()).unwrap();
        
        let users = manager.get_all_users();
        assert_eq!(users.len(), 2);
    }

    #[test]
    fn test_get_stats() {
        let mut manager = create_test_manager();
        let key1 = valid_ssh_key();
        let key2 = another_valid_ssh_key();
        
        manager.add_user(key1, "test_role1".to_string()).unwrap();
        manager.add_user(key2, "test_role2".to_string()).unwrap();
        
        let stats = manager.get_stats();
        assert_eq!(stats.total_users, 2);
        assert_eq!(*stats.role_counts.get("test_role1").unwrap_or(&0), 1);
        assert_eq!(*stats.role_counts.get("test_role2").unwrap_or(&0), 1);
    }

    #[test]
    fn test_validate_ssh_key_formats() {
        assert!(UserManager::validate_ssh_key("ssh-rsa AAAAB3NzaC1yc2E test@example.com"));
        assert!(UserManager::validate_ssh_key("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5 test@example.com"));
        assert!(UserManager::validate_ssh_key("ssh-dss AAAAB3NzaC1kc3M test@example.com"));
        
        assert!(!UserManager::validate_ssh_key("invalid-key"));
        assert!(!UserManager::validate_ssh_key("ssh-invalid AAAAB3NzaC1yc2E"));
        assert!(!UserManager::validate_ssh_key(""));
    }
}
