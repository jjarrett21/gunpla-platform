mod routes;

use axum::Router;
use sqlx::PgPool;
use routes::AppState;

pub fn app(pool: PgPool) -> Router {
    routes::router().with_state(AppState { pool })
}

pub fn cors_layer() -> tower_http::cors::CorsLayer {
    use std::env;
    use tower_http::cors::{Any, CorsLayer};

    if env::var("NODE_ENV").unwrap_or_default() == "production" {
        CorsLayer::new()
            .allow_methods([axum::http::Method::GET, axum::http::Method::POST])
            .allow_headers(Any)
            .allow_origin(
                env::var("FRONTEND_URL")
                    .unwrap_or_default()
                    .parse::<axum::http::HeaderValue>()
                    .unwrap_or_else(|_| "http://localhost:3000".parse().unwrap()),
            )
    } else {
        CorsLayer::permissive()
    }
}