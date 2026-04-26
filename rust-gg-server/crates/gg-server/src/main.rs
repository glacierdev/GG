use std::sync::{Arc, Mutex};
use tracing::{info, warn};
use warp::Filter;

use gg_types::{UserManager, RepositoryManager, Rules};
use gg_auth::{auth_check_filter, whitelist_add_filter, whitelist_get_filter, update_role_filter};
use gg_repo::{
    auth_filter, cleanup_filter, filter_filter, filtered_repos_get_filter,
    hello_filter, repo_init_filter, rules_upload_filter, storage_status_filter,
    push_auth_filter, backup_trigger_filter
};
use gg_backup::BackupManager;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let initial_roles = match Rules::load_or_empty() {
        Ok(rules) => {
            let roles = rules.extract_all_roles();
            if roles.is_empty() {
                info!("No roles found in rules.json");
                Vec::new()
            } else {
                info!("Loaded {} roles from rules.json: {:?}", roles.len(), roles);
                roles
            }
        }
        Err(e) => {
            warn!("Failed to load rules.json: {}", e);
            Vec::new()
        }
    };

    let user_manager = Arc::new(Mutex::new(UserManager::new(initial_roles.clone())));
    let repo_manager: Arc<Mutex<RepositoryManager>> = Arc::new(Mutex::new(RepositoryManager::new()));

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://gg_user:gg_password_secure_2024@gg-database:5432/gg_backup".to_string());

    match BackupManager::new(&database_url).await {
        Ok(mgr) => {
            let arc_mgr = Arc::new(mgr);
            repo_manager.lock().unwrap().set_backup_manager(arc_mgr.clone());
            info!("Backup system initialized");
        }
        Err(e) => {
            warn!("Failed to initialize backup system: {}", e);
        }
    }

    let whitelist_add = whitelist_add_filter(user_manager.clone());
    let whitelist_get = whitelist_get_filter(user_manager.clone());
    let auth_check = auth_check_filter(user_manager.clone());
    let update_role = update_role_filter(user_manager.clone());

    let hello = hello_filter();
    let auth = auth_filter(user_manager.clone());
    let filter = filter_filter(repo_manager.clone(), user_manager.clone());
    let repo_init = repo_init_filter(repo_manager.clone());
    let filtered_repos_get = filtered_repos_get_filter(repo_manager.clone());
    let cleanup = cleanup_filter(repo_manager.clone());
    let rules_upload = rules_upload_filter(user_manager.clone());
    let storage_status = storage_status_filter(repo_manager.clone());
    let push_auth = push_auth_filter(user_manager.clone());
    let backup_trigger = backup_trigger_filter(repo_manager.clone());
    let delete_filtered = gg_repo::handlers::admin::delete_filtered_repo_filter(repo_manager.clone());

    let routes = whitelist_add
        .or(whitelist_get)
        .or(auth_check)
        .or(update_role)
        .or(hello)
        .or(auth)
        .or(filter)
        .or(repo_init)
        .or(filtered_repos_get)
        .or(cleanup)
        .or(rules_upload)
        .or(storage_status)
        .or(push_auth)
        .or(backup_trigger)
        .or(delete_filtered);

    info!("GG server listening on http://0.0.0.0:3031 (roles: {:?})", initial_roles);

    warp::serve(routes).run(([0, 0, 0, 0], 3031)).await;
}
