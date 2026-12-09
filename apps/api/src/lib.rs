mod routes;

use axum::Router;
use gunpla_store::Store;
use sqlx::PgPool;
use std::sync::Arc;

pub use routes::AppState;

pub fn app(pool: PgPool, store: Arc<dyn Store>) -> Router {
    routes::router().with_state(AppState { pool, store })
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