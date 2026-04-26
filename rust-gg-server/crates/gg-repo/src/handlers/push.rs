use gg_storage::{PushAuthRequest, PushAuthResponse};
use gg_business::{AuthClient, Rules, PushValidator, ValidationResult};
use gg_git::GitOperations;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use tracing::{debug, error, info, warn};
use warp::Filter;

const RETURN_DETAILED_VIOLATION_INFO: bool = true;

pub fn push_auth_filter(
    user_manager: Arc<Mutex<gg_types::UserManager>>
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path!("push" / "auth")
        .and(warp::post())
        .and(warp::body::json())
        .and(warp::any().map(move || user_manager.clone()))
        .and_then(handle_push_authorization)
}

async fn handle_push_authorization(
    request: PushAuthRequest,
    user_manager: Arc<Mutex<gg_types::UserManager>>
) -> Result<impl warp::Reply, Infallible> {
    let key_preview = if request.auth.len() > 60 { &request.auth[..60] } else { &request.auth };
    debug!("Push authorization request from SSH key: {}", key_preview);

    let auth_client = AuthClient::new(user_manager);
    match auth_client.check_authentication(&request.auth).await {
        Ok(auth_response) => {
            if !auth_response.is_authenticated {
                warn!("Push denied: User not authenticated");
                let response = PushAuthResponse {
                    authorized: false,
                    message: "Authentication failed".to_string(),
                    role: None,
                    excluded_files: None,
                    violating_commits: None,
                };
                return Ok(warp::reply::with_status(
                    warp::reply::json(&response),
                    warp::http::StatusCode::UNAUTHORIZED,
                ));
            }

            let role = match auth_response.role {
                Some(r) => r,
                None => {
                    error!("Push authorization: User authenticated but no role found");
                    let response = PushAuthResponse {
                        authorized: false,
                        message: "No role assigned".to_string(),
                        role: None,
                        excluded_files: None,
                        violating_commits: None,
                    };
                    return Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::FORBIDDEN,
                    ));
                }
            };

            match Rules::load() {
                Ok(rules) => {
                    match rules.get_role_config(&request.repo_path, &role) {
                        Ok(role_config) => {
                            let has_excludes = !role_config.exclude_files.is_empty() ||
                                             !role_config.exclude_patterns.is_empty() ||
                                             !role_config.exclude_paths.is_empty();

                            if !has_excludes {
                                info!("Push authorized: Role '{}' has full access", role);
                                let response = PushAuthResponse {
                                    authorized: true,
                                    message: format!("Push authorized for role '{role}'"),
                                    role: Some(role),
                                    excluded_files: None,
                                    violating_commits: None,
                                };
                                return Ok(warp::reply::with_status(
                                    warp::reply::json(&response),
                                    warp::http::StatusCode::OK,
                                ));
                            }

                            match validate_push_contents(&request, role_config).await {
                                Ok(validation_result) => {
                                    if validation_result.is_valid {
                                        info!("Push authorized: Role '{}' commits don't violate exclusions", role);
                                        let response = PushAuthResponse {
                                            authorized: true,
                                            message: format!("Push authorized for role '{role}'"),
                                            role: Some(role),
                                            excluded_files: None,
                                            violating_commits: None,
                                        };
                                        Ok(warp::reply::with_status(
                                            warp::reply::json(&response),
                                            warp::http::StatusCode::OK,
                                        ))
                                    } else {
                                        info!("Push denied!");
                                        let violation_message = PushValidator::format_violation_message(
                                            &validation_result,
                                            RETURN_DETAILED_VIOLATION_INFO
                                        );
                                        let response = PushAuthResponse {
                                            authorized: false,
                                            message: violation_message,
                                            role: Some(role),
                                            excluded_files: if RETURN_DETAILED_VIOLATION_INFO {
                                                Some(validation_result.excluded_files)
                                            } else {
                                                None
                                            },
                                            violating_commits: if RETURN_DETAILED_VIOLATION_INFO {
                                                Some(validation_result.violating_commits)
                                            } else {
                                                None
                                            },
                                        };
                                        Ok(warp::reply::with_status(
                                            warp::reply::json(&response),
                                            warp::http::StatusCode::FORBIDDEN,
                                        ))
                                    }
                                }
                                Err(e) => {
                                    error!("Push validation failed: {}", e);
                                    let response = PushAuthResponse {
                                        authorized: false,
                                        message: format!("Push validation error: {e}"),
                                        role: Some(role),
                                        excluded_files: None,
                                        violating_commits: None,
                                    };
                                    Ok(warp::reply::with_status(
                                        warp::reply::json(&response),
                                        warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                                    ))
                                }
                            }
                        }
                        Err(e) => {
                            error!("Push authorization: Failed to get role config: {}", e);
                            let response = PushAuthResponse {
                                authorized: false,
                                message: format!("Configuration error: {e}"),
                                role: Some(role),
                                excluded_files: None,
                                violating_commits: None,
                            };
                            Ok(warp::reply::with_status(
                                warp::reply::json(&response),
                                warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                            ))
                        }
                    }
                }
                Err(e) => {
                    error!("Push authorization: Failed to load rules: {}", e);
                    let response = PushAuthResponse {
                        authorized: false,
                        message: format!("Rules loading error: {e}"),
                        role: Some(role),
                        excluded_files: None,
                        violating_commits: None,
                    };
                    Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                    ))
                }
            }
        }
        Err(e) => {
            error!("Push authorization: Authentication check failed: {}", e);
            let response = PushAuthResponse {
                authorized: false,
                message: format!("Authentication service error: {e}"),
                role: None,
                excluded_files: None,
                violating_commits: None,
            };
            Ok(warp::reply::with_status(
                warp::reply::json(&response),
                warp::http::StatusCode::INTERNAL_SERVER_ERROR,
            ))
        }
    }
}

async fn validate_push_contents(
    request: &PushAuthRequest,
    role_config: &gg_storage::RoleConfig,
) -> Result<ValidationResult, String> {
    let recent_commits = GitOperations::get_all_commits(&request.repo_path)?;
    let commits_to_check = if recent_commits.len() > 10 {
        &recent_commits[recent_commits.len() - 10..]
    } else {
        &recent_commits
    };

    PushValidator::validate_push_commits(
        &request.repo_path,
        commits_to_check,
        role_config,
    )
}
