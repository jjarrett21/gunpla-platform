use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::Json,
    routing::{get, post},
    Router,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::sync::{Arc, Mutex};
use tower_http::cors::{CorsLayer, Any};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GunplaModel {
    pub id: String,
    pub name: String,
    pub series: String,
    pub scale: String,
    pub price: Option<u32>,
    pub images: Vec<String>,
    pub source_url: String,
    pub scraped_at: DateTime<Utc>,
    pub description: Option<String>,
    pub manual_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    q: String,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    status: String,
    timestamp: DateTime<Utc>,
    version: String,
}

type SharedState = Arc<Mutex<Vec<GunplaModel>>>;

#[tokio::main]
async fn main() {
    // Initialize sample data
    let sample_data = vec![
        GunplaModel {
            id: Uuid::new_v4().to_string(),
            name: "RX-78-2 Gundam (Real Grade)".to_string(),
            series: "Mobile Suit Gundam".to_string(),
            scale: "1/144".to_string(),
            price: Some(2200),
            images: vec!["https://images.hobbylink.tv/mk/400/ACE60316.jpg".to_string()],
            source_url: "https://bandai-hobby.net/item/2429/".to_string(),
            scraped_at: Utc::now(),
            description: Some("The original Gundam from the Universal Century timeline".to_string()),
            manual_url: Some("https://www.1999.co.jp/itbig44/10444458z2.jpg".to_string()),
        },
        GunplaModel {
            id: Uuid::new_v4().to_string(),
            name: "Strike Freedom Gundam (Master Grade)".to_string(),
            series: "Mobile Suit Gundam SEED Destiny".to_string(),
            scale: "1/100".to_string(),
            price: Some(6000),
            images: vec!["https://images.hobbylink.tv/mk/400/BAN5057403.jpg".to_string()],
            source_url: "https://bandai-hobby.net/item/1836/".to_string(),
            scraped_at: Utc::now(),
            description: Some("Kira Yamato's ultimate machine".to_string()),
            manual_url: Some("https://dalong.net/reviews/mg/m179/p/m179_m0001.JPG".to_string()),
        },
        GunplaModel {
            id: Uuid::new_v4().to_string(),
            name: "Barbatos (Iron-Blooded Orphans) High Grade".to_string(),
            series: "Mobile Suit Gundam: Iron-Blooded Orphans".to_string(),
            scale: "1/144".to_string(),
            price: Some(1800),
            images: vec!["https://images.hobbylink.tv/mk/400/BAN5055585.jpg".to_string()],
            source_url: "https://bandai-hobby.net/item/2145/".to_string(),
            scraped_at: Utc::now(),
            description: Some("Mikazuki Augus's trusty mobile suit".to_string()),
            manual_url: Some("https://dalong.net/reviews/hg/h601/p/h601_m0001.JPG".to_string()),
        },
        GunplaModel {
            id: Uuid::new_v4().to_string(),
            name: "Nu Gundam Ver.Ka (Master Grade)".to_string(),
            series: "Mobile Suit Gundam: Char's Counterattack".to_string(),
            scale: "1/100".to_string(),
            price: Some(7200),
            images: vec!["https://images.hobbylink.tv/mk/400/BAN5058279.jpg".to_string()],
            source_url: "https://bandai-hobby.net/item/2019/".to_string(),
            scraped_at: Utc::now(),
            description: Some("Amuro Ray's final mobile suit with psychoframe technology".to_string()),
            manual_url: Some("https://dalong.net/reviews/mg/m230/p/m230_m0001.JPG".to_string()),
        },
        GunplaModel {
            id: Uuid::new_v4().to_string(),
            name: "Wing Gundam Zero EW (Real Grade)".to_string(),
            series: "Mobile Suit Gundam Wing: Endless Waltz".to_string(),
            scale: "1/144".to_string(),
            price: Some(2750),
            images: vec!["https://images.hobbylink.tv/mk/400/BAN5057737.jpg".to_string()],
            source_url: "https://bandai-hobby.net/item/1963/".to_string(),
            scraped_at: Utc::now(),
            description: Some("Heero Yuy's ultimate Gundam with angel wings".to_string()),
            manual_url: Some("https://dalong.net/reviews/rg/rg33/p/rg33_m0001.JPG".to_string()),
        },
    ];

    let shared_state = Arc::new(Mutex::new(sample_data));

    // Configure CORS for production
    let cors = if env::var("NODE_ENV").unwrap_or_default() == "production" {
        CorsLayer::new()
            .allow_methods([axum::http::Method::GET, axum::http::Method::POST])
            .allow_headers(Any)
            .allow_origin(
                env::var("FRONTEND_URL")
                    .unwrap_or_default()
                    .parse::<axum::http::HeaderValue>()
                    .unwrap_or_else(|_| "http://localhost:3000".parse().unwrap())
            )
    } else {
        CorsLayer::permissive()
    };

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/api/v1/gunpla", get(list_gunpla))
        .route("/api/v1/gunpla/search", get(search_gunpla))
        .with_state(shared_state)
        .layer(cors);

    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    let bind_addr = format!("0.0.0.0:{}", port);
    
    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .unwrap();

    println!("🚀 Gunpla API server running on http://{}", bind_addr);
    println!("📚 Available endpoints:");
    println!("  GET /health - Health check");
    println!("  GET /api/v1/gunpla - List all gunpla models");
    println!("  GET /api/v1/gunpla/search?q=<query> - Search gunpla models");

    axum::serve(listener, app).await.unwrap();
}

async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "healthy".to_string(),
        timestamp: Utc::now(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

async fn list_gunpla(State(state): State<SharedState>) -> Json<Vec<GunplaModel>> {
    let models = state.lock().unwrap();
    Json(models.clone())
}

async fn search_gunpla(
    State(state): State<SharedState>,
    Query(params): Query<SearchQuery>,
) -> Result<Json<Vec<GunplaModel>>, StatusCode> {
    let models = state.lock().unwrap();
    let query = params.q.to_lowercase();
    
    if query.is_empty() {
        return Ok(Json(vec![]));
    }

    let results: Vec<GunplaModel> = models
        .iter()
        .filter(|model| {
            model.name.to_lowercase().contains(&query)
                || model.series.to_lowercase().contains(&query)
                || model.scale.to_lowercase().contains(&query)
        })
        .cloned()
        .collect();

    Ok(Json(results))
}
