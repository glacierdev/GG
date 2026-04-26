use gg_types::{
    FilteredReposResponse, FilterRequest, FilterResponse,
    FilterStatus, RepoInitRequest, RepoInitResponse, RepositoryManager
};
use gg_business::AuthClient;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use tracing::{debug, error, info, warn};
use warp::Filter;

pub fn filter_filter(
    repo_manager: Arc<Mutex<RepositoryManager>>,
    user_manager: Arc<Mutex<gg_types::UserManager>>,
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path("filter")
        .and(warp::post())
        .and(warp::body::json())
        .and(warp::any().map(move || repo_manager.clone()))
        .and(warp::any().map(move || user_manager.clone()))
        .and_then(
            |request: FilterRequest,
             repo_manager: Arc<Mutex<RepositoryManager>>,
             user_manager: Arc<Mutex<gg_types::UserManager>>| async move {
                let key_preview = if request.auth.len() > 60 { &request.auth[..60] } else { &request.auth };
                debug!("Received /filter request with SSH key: {} for repo: {}", key_preview, request.repo_path);

                let auth_client = AuthClient::new(user_manager);
                let auth_response = match auth_client.check_authentication(&request.auth).await {
                    Ok(response) => response,
                    Err(e) => {
                        error!("Authentication check failed: {}", e);
                        let response = FilterResponse {
                            status: "error".to_string(),
                            message: format!("Authentication service error: {e}"),
                            filtered_path: None,
                        };
                        return Ok::<_, Infallible>(warp::reply::with_status(
                            warp::reply::json(&response),
                            warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                        ));
                    }
                };

                if !auth_response.is_authenticated {
                    warn!("Unauthenticated filter request");
                    let response = FilterResponse {
                        status: "failure".to_string(),
                        message: "Authentication required".to_string(),
                        filtered_path: None,
                    };
                    return Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::UNAUTHORIZED,
                    ));
                }

                let role = auth_response.role.unwrap_or_default();
                info!("Processing filter request for role: {}", role);

                let filter_status = {
                    let mut manager = repo_manager.lock().unwrap();
                    manager.get_filtered_path(&request.repo_path, &role)
                };

                match filter_status {
                    Ok(FilterStatus::NoFilteringNeeded) => {
                        info!("No filtering needed for role {}", role);
                        let response = FilterResponse {
                            status: "success".to_string(),
                            message: "No filtering needed for this role".to_string(),
                            filtered_path: Some(request.repo_path),
                        };
                        Ok(warp::reply::with_status(
                            warp::reply::json(&response),
                            warp::http::StatusCode::OK,
                        ))
                    }
                    Ok(FilterStatus::Cached(cached_path)) => {
                        info!("Using cached filtered repository: {}", cached_path);
                        let response = FilterResponse {
                            status: "success".to_string(),
                            message: "Using cached filtered repository".to_string(),
                            filtered_path: Some(cached_path),
                        };
                        Ok(warp::reply::with_status(
                            warp::reply::json(&response),
                            warp::http::StatusCode::OK,
                        ))
                    }
                    Ok(FilterStatus::FilteringRequired) => {
                        info!("Filtering required for role {}", role);

                        let filtered_path = {
                            let mut manager = repo_manager.lock().unwrap();
                            manager.perform_filtering(&request.repo_path, &role)
                        };

                        match filtered_path {
                            Ok(path) => {
                                info!("Repository filtered successfully: {}", path);
                                let response = FilterResponse {
                                    status: "success".to_string(),
                                    message: "Repository filtered successfully".to_string(),
                                    filtered_path: Some(path),
                                };
                                Ok(warp::reply::with_status(
                                    warp::reply::json(&response),
                                    warp::http::StatusCode::OK,
                                ))
                            }
                            Err(e) => {
                                error!("Repository filtering failed: {}", e);
                                let response = FilterResponse {
                                    status: "error".to_string(),
                                    message: format!("Repository filtering failed: {e}"),
                                    filtered_path: None,
                                };
                                Ok(warp::reply::with_status(
                                    warp::reply::json(&response),
                                    warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                                ))
                            }
                        }
                    }
                    Err(e) => {
                        error!("Filter status check failed: {}", e);
                        let response = FilterResponse {
                            status: "error".to_string(),
                            message: format!("Filter status check failed: {e}"),
                            filtered_path: None,
                        };
                        Ok(warp::reply::with_status(
                            warp::reply::json(&response),
                            warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                        ))
                    }
                }
            },
        )
}

pub fn repo_init_filter(
    repo_manager: Arc<Mutex<RepositoryManager>>
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path!("repo" / "init")
        .and(warp::post())
        .and(warp::body::json())
        .and(warp::any().map(move || repo_manager.clone()))
        .and_then(|request: RepoInitRequest, repo_manager: Arc<Mutex<RepositoryManager>>| async move {
            debug!("Received /repo/init request for: {}", request.repo_path);

            let result = {
                let mut manager = repo_manager.lock().unwrap();
                manager.initialize_repo(request.repo_path.clone())
            };

            match result {
                Ok(message) => {
                    let response = RepoInitResponse {
                        status: "success".to_string(),
                        message,
                    };
                    Ok::<_, Infallible>(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::OK,
                    ))
                }
                Err(error) => {
                    error!("Repository initialization failed: {}", error);
                    let response = RepoInitResponse {
                        status: "error".to_string(),
                        message: format!("Repository initialization failed: {error}"),
                    };
                    Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                    ))
                }
            }
        })
}

pub fn filtered_repos_get_filter(
    repo_manager: Arc<Mutex<RepositoryManager>>
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path("filtered_repos")
        .and(warp::get())
        .and(warp::any().map(move || repo_manager.clone()))
        .map(|repo_manager: Arc<Mutex<RepositoryManager>>| {
            let (repositories, stats) = {
                let manager = repo_manager.lock().unwrap();
                (manager.get_all_repositories(), manager.get_stats())
            };

            let response = FilteredReposResponse { repositories, stats };

            debug!(
                "Filtered repos requested - {} repositories total (role1: {}, role2: {})",
                response.stats.total_repositories,
                response.stats.role1_cached,
                response.stats.role2_cached
            );
            warp::reply::json(&response)
        })
}

pub fn cleanup_filter(
    repo_manager: Arc<Mutex<RepositoryManager>>
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path("cleanup")
        .and(warp::post())
        .and(warp::any().map(move || repo_manager.clone()))
        .map(|repo_manager: Arc<Mutex<RepositoryManager>>| {
            let removed_count = {
                let mut manager = repo_manager.lock().unwrap();
                manager.cleanup_old_repos()
            };

            info!("Cleanup completed, removed {} repositories", removed_count);
            let response = serde_json::json!({
                "status": "success",
                "message": format!("Cleanup completed, removed {} repositories", removed_count),
                "removed_count": removed_count
            });
            warp::reply::json(&response)
        })
}
