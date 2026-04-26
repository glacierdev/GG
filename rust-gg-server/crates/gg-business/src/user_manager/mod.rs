use std::collections::HashSet;
use crate::auth::{User, AuthStatus, UserInfo, UserStats};

pub struct UserManager {
    pub users: HashSet<User>,
    pub supported_roles: Vec<String>,
}

impl UserManager {
    pub fn new(supported_roles: Vec<String>) -> Self {
        Self {
            users: HashSet::new(),
            supported_roles,
        }
    }

    pub fn add_user(&mut self, key: String, role: String) -> Result<User, String> {
        if !self.supported_roles.contains(&role) {
            return Err(format!(
                "Unsupported role: {}. Supported roles are: {:?}",
                role, self.supported_roles
            ));
        }

        if !Self::validate_ssh_key(&key) {
            return Err("Invalid SSH key format".to_string());
        }

        let user = User {
            key: key.clone(),
            role: role.clone(),
        };

        if std::path::Path::new("/home/git/.ssh").exists() {
            if let Err(e) = Self::add_to_authorized_keys(&key) {
                return Err(format!("Failed to add SSH key to authorized_keys: {e}"));
            }
        }

        self.users.insert(user.clone());
        Ok(user)
    }

    pub fn update_user_role(&mut self, key: String, new_role: String) -> Result<User, String> {
        if !self.supported_roles.contains(&new_role) {
            return Err(format!(
                "Unsupported role: {}. Supported roles are: {:?}",
                new_role, self.supported_roles
            ));
        }

        if !Self::validate_ssh_key(&key) {
            return Err("Invalid SSH key format".to_string());
        }

        let existing_user = self.users.iter()
            .find(|user| user.key == key)
            .cloned();

        if let Some(old_user) = existing_user {
            self.users.remove(&old_user);

            let updated_user = User {
                key: key.clone(),
                role: new_role.clone(),
            };

            self.users.insert(updated_user.clone());
            Ok(updated_user)
        } else {
            Err("User with SSH key not found in whitelist".to_string())
        }
    }

    pub fn authenticate(&self, key: &str) -> AuthStatus {
        if !Self::validate_ssh_key(key) {
            return AuthStatus::InvalidKey;
        }

        for user in &self.users {
            if user.key == key {
                return AuthStatus::Authenticated(user.role.clone());
            }
        }

        AuthStatus::NotFound
    }

    pub fn get_all_users(&self) -> Vec<UserInfo> {
        self.users
            .iter()
            .map(|user| UserInfo {
                role: user.role.clone(),
                key_preview: if user.key.len() > 60 {
                    user.key[..60].to_string()
                } else {
                    user.key.clone()
                },
            })
            .collect()
    }

    pub fn get_stats(&self) -> UserStats {
        let mut role_counts = std::collections::HashMap::new();
        
        for user in &self.users {
            *role_counts.entry(user.role.clone()).or_insert(0) += 1;
        }
        
        UserStats {
            total_users: self.users.len(),
            role_counts,
            supported_roles: self.supported_roles.clone(),
        }
    }

    pub fn update_supported_roles(&mut self, new_roles: Vec<String>) {
        tracing::info!("Updating supported roles from {:?} to {:?}", self.supported_roles, new_roles);
        self.supported_roles = new_roles;
    }

    pub fn get_supported_roles(&self) -> &Vec<String> {
        &self.supported_roles
    }

    fn validate_ssh_key(key: &str) -> bool {
        key.starts_with("ssh-rsa ") || key.starts_with("ssh-ed25519 ") || key.starts_with("ssh-dss ")
    }

    fn add_to_authorized_keys(key: &str) -> Result<(), String> {
        use std::fs::OpenOptions;
        use std::io::Write;

        let authorized_keys_path = "/home/git/.ssh/authorized_keys";

        if cfg!(test) {
            return Ok(());
        }

        let formatted_key = format!("environment=\"SSH_PUBLIC_KEY={key}\" {key}\n");

        match OpenOptions::new()
            .create(true)
            .append(true)
            .open(authorized_keys_path)
        {
            Ok(mut file) => {
                if let Err(e) = file.write_all(formatted_key.as_bytes()) {
                    return Err(format!("Failed to write to authorized_keys: {e}"));
                }
                Ok(())
            }
            Err(e) => {
                Err(format!("Failed to open authorized_keys file: {e}"))
            }
        }
    }
}

#[cfg(test)]
pub mod tests;

