use gg_types::{
    AddUserResponse, AuthCheckRequest, UserManager, WhitelistAddRequest,
    WhitelistResponse, UpdateRoleRequest, UpdateRoleResponse
};
use std::sync::{Arc, Mutex};
use std::convert::Infallible;
use tracing::{debug, error, warn};
use warp::Filter;

pub fn whitelist_add_filter(
    user_manager: Arc<Mutex<UserManager>>
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path!("whitelist" / "add")
        .and(warp::post())
        .and(warp::body::json())
        .and(warp::any().map(move || user_manager.clone()))
        .and_then(
            |request: WhitelistAddRequest, user_manager: Arc<Mutex<UserManager>>| async move {
                let key_preview = if request.ssh_key.len() > 60 {
                    &request.ssh_key[..60]
                } else {
                    &request.ssh_key
                };

                debug!("Adding SSH key to whitelist: {} with role: {}", key_preview, request.role);

                let result = {
                    let mut manager = user_manager.lock().unwrap();
                    manager.add_user(request.ssh_key, request.role.clone())
                };

                match result {
                    Ok(_user) => {
                        let response = AddUserResponse {
                            status: "success".to_string(),
                            message: "SSH key added to whitelist".to_string(),
                            role: request.role,
                        };
                        Ok::<_, Infallible>(warp::reply::with_status(
                            warp::reply::json(&response),
                            warp::http::StatusCode::OK,
                        ))
                    }
                    Err(error) => {
                        error!("Failed to add SSH key: {}", error);
                        let response = AddUserResponse {
                            status: "error".to_string(),
                            message: error,
                            role: "".to_string(),
                        };
                        Ok(warp::reply::with_status(
                            warp::reply::json(&response),
                            warp::http::StatusCode::BAD_REQUEST,
                        ))
                    }
                }
            },
        )
}

pub fn whitelist_get_filter(
    user_manager: Arc<Mutex<UserManager>>
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path("whitelist")
        .and(warp::get())
        .and(warp::any().map(move || user_manager.clone()))
        .map(|user_manager: Arc<Mutex<UserManager>>| {
            let (users, stats) = {
                let manager = user_manager.lock().unwrap();
                (manager.get_all_users(), manager.get_stats())
            };

            let response = WhitelistResponse { users, stats };

            debug!(
                "Whitelist requested - {} users total, role counts: {:?}",
                response.stats.total_users,
                response.stats.role_counts
            );
            warp::reply::json(&response)
        })
}

pub fn auth_check_filter(
    user_manager: Arc<Mutex<UserManager>>
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path!("auth" / "check")
        .and(warp::post())
        .and(warp::body::json())
        .and(warp::any().map(move || user_manager.clone()))
        .map(
            |request: AuthCheckRequest, user_manager: Arc<Mutex<UserManager>>| {
                let key_preview = if request.ssh_key.len() > 60 {
                    &request.ssh_key[..60]
                } else {
                    &request.ssh_key
                };

                debug!("Received /auth/check request for SSH key: {}", key_preview);

                let auth_status = {
                    let manager = user_manager.lock().unwrap();
                    manager.authenticate(&request.ssh_key)
                };

                match &auth_status {
                    gg_types::AuthStatus::Authenticated(role) => {
                        debug!("SSH key found in whitelist with role: {}", role);
                    }
                    gg_types::AuthStatus::NotFound => {
                        warn!("SSH key not in whitelist");
                    }
                    gg_types::AuthStatus::InvalidKey => {
                        warn!("Invalid SSH key format");
                    }
                }

                let response = auth_status.to_response();
                warp::reply::json(&response)
            },
        )
}

pub fn update_role_filter(
    user_manager: Arc<Mutex<UserManager>>
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path!("user" / "update-role")
        .and(warp::post())
        .and(warp::body::json())
        .and(warp::any().map(move || user_manager.clone()))
        .and_then(
            |request: UpdateRoleRequest, user_manager: Arc<Mutex<UserManager>>| async move {
                let key_preview = if request.ssh_key.len() > 60 {
                    &request.ssh_key[..60]
                } else {
                    &request.ssh_key
                };

                debug!("Updating user role for SSH key: {} to role: {}", key_preview, request.new_role);

                let current_role = {
                    let manager = user_manager.lock().unwrap();
                    manager.users.iter()
                        .find(|user| user.key == request.ssh_key)
                        .map(|user| user.role.clone())
                };

                let result = {
                    let mut manager = user_manager.lock().unwrap();
                    manager.update_user_role(request.ssh_key, request.new_role.clone())
                };

                match result {
                    Ok(_user) => {
                        let response = UpdateRoleResponse {
                            status: "success".to_string(),
                            message: "User role updated successfully".to_string(),
                            old_role: current_role,
                            new_role: request.new_role,
                        };
                        Ok::<_, Infallible>(warp::reply::with_status(
                            warp::reply::json(&response),
                            warp::http::StatusCode::OK,
                        ))
                    }
                    Err(error) => {
                        error!("Failed to update user role: {}", error);
                        let response = UpdateRoleResponse {
                            status: "error".to_string(),
                            message: error,
                            old_role: current_role,
                            new_role: "".to_string(),
                        };
                        Ok(warp::reply::with_status(
                            warp::reply::json(&response),
                            warp::http::StatusCode::BAD_REQUEST,
                        ))
                    }
                }
            },
        )
}
