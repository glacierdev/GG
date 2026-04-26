use gg_types::HelloRequest;
use tracing::debug;
use warp::Filter;

pub fn hello_filter() -> impl warp::Filter<Extract = impl warp::Reply, Error = warp::Rejection> + Clone {
    warp::path("hello")
        .and(warp::post())
        .and(warp::body::json())
        .map(|request: HelloRequest| {
            debug!("Received hello request: {}", request.command);
            let response = serde_json::json!({
                "status": "success",
                "message": format!("Hello! Command received: {}", request.command)
            });
            warp::reply::json(&response)
        })
}
