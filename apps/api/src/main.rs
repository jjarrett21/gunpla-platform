use gunpla_api::{app, cors_layer};
use std::env;

#[tokio::main]
async fn main() {
    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://localhost/gunpla".to_string());

    let pool = gunpla_db::connect(&database_url)
        .await
        .expect("connect to database");

    let app = app(pool).layer(cors_layer());

    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    let bind_addr = format!("0.0.0.0:{port}");

    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .expect("bind listener");

    println!("Gunpla API server running on http://{bind_addr}");
    println!("  GET /health");
    println!("  GET /api/v1/kits");
    println!("  GET /api/v1/kits/{{id}}");
    println!("  GET /api/v1/kits/{{id}}/steps");

    axum::serve(listener, app).await.unwrap();
}