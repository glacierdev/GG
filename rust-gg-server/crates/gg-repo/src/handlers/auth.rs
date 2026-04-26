use gg_types::{AuthRequest, AuthResponse, UserManager};
use gg_business::AuthClient;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use tracing::{debug, error, info, warn};
use warp::Filter;

pub fn auth_filter(
    user_manager: Arc<Mutex<UserManager>>
) -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path("auth")
        .and(warp::post())
        .and(warp::body::json())
        .and(warp::any().map(move || user_manager.clone()))
        .and_then(|request: AuthRequest, user_manager: Arc<Mutex<UserManager>>| async move {
            let key_preview = if request.auth.len() > 60 { &request.auth[..60] } else { &request.auth };
            debug!("Received /auth request with SSH key: {}", key_preview);

            if request.auth == "unknown-key" {
                warn!("Unknown SSH key, authentication failed");
                let response = AuthResponse {
                    status: "failure".to_string(),
                    message: Some("Unknown SSH key".to_string()),
                };
                return Ok::<_, Infallible>(warp::reply::with_status(
                    warp::reply::json(&response),
                    warp::http::StatusCode::UNAUTHORIZED,
                ));
            }

            let auth_client = AuthClient::new(user_manager);
            match auth_client.check_authentication(&request.auth).await {
                Ok(auth_response) => {
                    if auth_response.is_authenticated {
                        info!("Authentication successful for role: {:?}", auth_response.role);
                        let response = AuthResponse {
                            status: "success".to_string(),
                            message: Some(format!("Authenticated with role: {:?}", auth_response.role)),
                        };
                        Ok(warp::reply::with_status(
                            warp::reply::json(&response),
                            warp::http::StatusCode::OK,
                        ))
                    } else {
                        warn!("Authentication failed: {}", auth_response.message);
                        let response = AuthResponse {
                            status: "failure".to_string(),
                            message: Some(auth_response.message),
                        };
                        Ok(warp::reply::with_status(
                            warp::reply::json(&response),
                            warp::http::StatusCode::UNAUTHORIZED,
                        ))
                    }
                }
                Err(e) => {
                    error!("Authentication check failed: {}", e);
                    let response = AuthResponse {
                        status: "error".to_string(),
                        message: Some(format!("Authentication service error: {e}")),
                    };
                    Ok(warp::reply::with_status(
                        warp::reply::json(&response),
                        warp::http::StatusCode::INTERNAL_SERVER_ERROR,
                    ))
                }
            }
        })
}
