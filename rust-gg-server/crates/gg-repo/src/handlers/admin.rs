use gg_types::{RepositoryManager, RulesUploadRequest, RulesUploadResponse, Rules, UserManager};
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use tracing::{debug, error, info};
use warp::Filter;

#[derive(Debug, Deserialize)]
pub struct StorageStatusRequest {
    pub repo_path: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
pub struct StorageStatusResponse {
    pub status: String,
    pub repo_path: String,
    pub role: String,
    pub needs_update: bool,
    pub filtered_repo_info: Option<serde_json::Value>,
    pub commit_counts: serde_json::Value,
}

#[derive(Debug, Deserialize)]
pub struct BackupTriggerRequest {
    pub repo_path: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
pub struct BackupTriggerResponse {
    pub success: bool,
    pub message: String,
    pub commits_backed_up: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct DeleteFilteredRepoRequest {
    pub repo_path: String,
    pub role: String,
}

#[derive(Debug, Serialize)]
pub struct DeleteFilteredRepoResponse {
    pub success: bool,
    pub message: String,
}

pub fn rules_upload_filter(
    user_manager: Arc<Mutex<UserManager>>
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path!("rules" / "upload")
        .and(warp::post())
        .and(warp::body::json())
        .and(warp::any().map(move || user_manager.clone()))
        .and_then(|request: RulesUploadRequest, user_manager: Arc<Mutex<UserManager>>| async move {
            debug!("Received rules upload request with {} repositories", request.repositories.len());

            let rules = Rules {
                version: request.version,
                repositories: request.repositories.clone(),
            };

            let new_roles = rules.extract_all_roles();
            info!("Extracted {} roles from uploaded rules: {:?}", new_roles.len(), new_roles);

            match rules.save() {
                Ok(_) => {
                    {
                        let mut manager = user_manager.lock().unwrap();
                        let old_roles = manager.get_supported_roles().clone();
                        manager.update_supported_roles(new_roles.clone());
                        info!("Updated supported roles from {:?} to {:?}", old_roles, new_roles);
                    }

                    let response = RulesUploadResponse {
                        status: "success".to_string(),
                        message: format!("Rules uploaded successfully. {} roles available: {:?}",
                                       new_roles.len(), new_roles),
                        repositories_updated: request.repositories.len(),
                    };
                    info!("Rules uploaded successfully, {} repositories updated, {} roles available",
                          request.repositories.len(), new_roles.len());
                    Ok::<_, Infallible>(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::OK,
                    ))
                }
                Err(e) => {
                    error!("Failed to save rules: {}", e);
                    let response = RulesUploadResponse {
                        status: "error".to_string(),
                        message: format!("Failed to save rules: {e}"),
                        repositories_updated: 0,
                    };
                    Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                    ))
                }
            }
        })
}

pub fn storage_status_filter(
    repo_manager: Arc<Mutex<RepositoryManager>>,
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path("storage")
        .and(warp::path("status"))
        .and(warp::post())
        .and(warp::body::json())
        .map(move |request: StorageStatusRequest| {
            let manager = repo_manager.lock().unwrap();

            if let Some(repo_info) = manager.get_storage().storage.repos.get(&request.repo_path) {
                let filtered_info = repo_info.filtered_repos_info.get(&request.role);

                let needs_update = filtered_info.map(|info| info.need_update).unwrap_or(true);

                let filtered_repo_info = filtered_info.map(|info| serde_json::json!({
                    "repo_path": info.repo_path,
                    "need_update": info.need_update,
                    "commits_count": info.commits.len(),
                    "exists": std::path::Path::new(&info.repo_path).exists()
                }));

                let commit_counts = serde_json::json!({
                    "original_commits": repo_info.commits.len(),
                    "filtered_commits": filtered_info.map(|info| info.commits.len()).unwrap_or(0)
                });

                let response = StorageStatusResponse {
                    status: "success".to_string(),
                    repo_path: request.repo_path,
                    role: request.role,
                    needs_update,
                    filtered_repo_info,
                    commit_counts,
                };

                info!("Storage status check: role={}, needs_update={}", response.role, needs_update);
                warp::reply::with_status(
                    warp::reply::json(&response),
                    warp::http::StatusCode::OK,
                )
            } else {
                let response = serde_json::json!({
                    "status": "not_found",
                    "message": "Repository not found in storage",
                    "repo_path": request.repo_path,
                    "role": request.role
                });
                warp::reply::with_status(
                    warp::reply::json(&response),
                    warp::http::StatusCode::NOT_FOUND,
                )
            }
        })
}

pub fn backup_trigger_filter(
    repo_manager: Arc<Mutex<RepositoryManager>>,
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path("backup")
        .and(warp::path("trigger"))
        .and(warp::post())
        .and(warp::body::json())
        .and(warp::any().map(move || repo_manager.clone()))
        .and_then(|request: BackupTriggerRequest, repo_manager: Arc<Mutex<RepositoryManager>>| async move {
            info!("Received backup trigger request for {}/{}", request.repo_path, request.role);

            let (filtered_info, backup_manager) = {
                let manager = repo_manager.lock().unwrap();

                let repo_info = manager.get_storage().storage.repos.get(&request.repo_path);
                if repo_info.is_none() {
                    let response = BackupTriggerResponse {
                        success: false,
                        message: format!("Repository {} not found in storage", request.repo_path),
                        commits_backed_up: None,
                    };
                    return Ok::<_, Infallible>(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::NOT_FOUND,
                    ));
                }

                let repo_info = repo_info.unwrap();
                let filtered_info = repo_info.filtered_repos_info.get(&request.role);

                if filtered_info.is_none() {
                    let response = BackupTriggerResponse {
                        success: false,
                        message: format!("Filtered repo for role {} not found", request.role),
                        commits_backed_up: None,
                    };
                    return Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::NOT_FOUND,
                    ));
                }

                let filtered_info = filtered_info.unwrap().clone();

                if !std::path::Path::new(&filtered_info.repo_path).exists() {
                    let response = BackupTriggerResponse {
                        success: false,
                        message: format!("Filtered repo does not exist on disk: {}", filtered_info.repo_path),
                        commits_backed_up: None,
                    };
                    return Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::NOT_FOUND,
                    ));
                }

                let backup_manager = manager.get_backup_manager();
                if backup_manager.is_none() {
                    let response = BackupTriggerResponse {
                        success: false,
                        message: "Backup system not initialized".to_string(),
                        commits_backed_up: None,
                    };
                    return Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::SERVICE_UNAVAILABLE,
                    ));
                }

                (filtered_info, backup_manager.unwrap())
            };

            match backup_manager.backup_filtered_repo(&request.repo_path, &request.role, &filtered_info).await {
                Ok(result) => {
                    info!("Backup successful: {}/{} - {} commits", request.repo_path, request.role, result.commits_backed_up);
                    let response = BackupTriggerResponse {
                        success: true,
                        message: result.message,
                        commits_backed_up: Some(result.commits_backed_up),
                    };
                    Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::OK,
                    ))
                }
                Err(e) => {
                    error!("Backup failed for {}/{}: {}", request.repo_path, request.role, e);
                    let response = BackupTriggerResponse {
                        success: false,
                        message: format!("Backup failed: {e}"),
                        commits_backed_up: None,
                    };
                    Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                    ))
                }
            }
        })
}

pub fn delete_filtered_repo_filter(
    repo_manager: Arc<Mutex<RepositoryManager>>,
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path("test")
        .and(warp::path("delete-filtered"))
        .and(warp::post())
        .and(warp::body::json())
        .and(warp::any().map(move || repo_manager.clone()))
        .and_then(|request: DeleteFilteredRepoRequest, _repo_manager: Arc<Mutex<RepositoryManager>>| async move {
            info!("Deleting filtered repo {}/{}", request.repo_path, request.role);

            let filtered_path = format!("/srv/git/filtered/{}-{}",
                request.repo_path.trim_start_matches("/srv/git/").trim_end_matches(".git"),
                request.role);

            match std::fs::remove_dir_all(&filtered_path) {
                Ok(_) => {
                    info!("Deleted {}", filtered_path);
                    let response = DeleteFilteredRepoResponse {
                        success: true,
                        message: format!("Deleted: {filtered_path}"),
                    };
                    Ok::<_, Infallible>(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::OK,
                    ))
                }
                Err(e) => {
                    error!("Failed to delete {}: {}", filtered_path, e);
                    let response = DeleteFilteredRepoResponse {
                        success: false,
                        message: format!("Error: {e}"),
                    };
                    Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                    ))
                }
            }
        })
}
