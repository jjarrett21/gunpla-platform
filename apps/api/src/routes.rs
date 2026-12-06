use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Json, Response},
    routing::get,
    Router,
};
use chrono::{DateTime, Utc};
use gunpla_db::{get_kit, list_kits, list_steps, Kit, KitQuery, Step};
use serde::{Deserialize, Serialize};
use std::env;
use std::path::PathBuf;

#[derive(Clone)]
pub struct AppState {
    pub pool: sqlx::PgPool,
}

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    status: String,
    timestamp: DateTime<Utc>,
    version: String,
}

#[derive(Debug, Deserialize)]
pub struct KitsListQuery {
    q: Option<String>,
    grade: Option<String>,
    page: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct KitsListResponse {
    items: Vec<Kit>,
    total: i64,
    page: i64,
    per_page: i64,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

const PER_PAGE: i64 = 24;
const MAX_QUERY_PARAM_LEN: usize = 200;

fn validate_optional_query_param(value: &str) -> Result<(), StatusCode> {
    if value.contains('\0') || value.chars().count() > MAX_QUERY_PARAM_LEN {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}

fn dev_files_enabled() -> bool {
    env::var("GUNPLA_DEV_FILES")
        .map(|v| v == "1")
        .unwrap_or(false)
}

pub fn router() -> Router<AppState> {
    let mut router = Router::new()
        .route("/health", get(health_check))
        .route("/api/v1/kits", get(list_kits_handler))
        .route("/api/v1/kits/:id", get(get_kit_handler))
        .route("/api/v1/kits/:id/steps", get(list_kit_steps_handler));

    if dev_files_enabled() {
        router = router.route("/files/pages/:kit_id/:page_file", get(serve_page_file));
    }

    router
}

async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "healthy".to_string(),
        timestamp: Utc::now(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

async fn list_kits_handler(
    State(state): State<AppState>,
    Query(params): Query<KitsListQuery>,
) -> Result<Json<KitsListResponse>, StatusCode> {
    if let Some(ref q) = params.q {
        validate_optional_query_param(q)?;
    }
    if let Some(ref grade) = params.grade {
        validate_optional_query_param(grade)?;
    }

    let page = params.page.unwrap_or(1).max(1);
    let query = KitQuery {
        q: params.q.filter(|s| !s.is_empty()),
        grade: params.grade.filter(|s| !s.is_empty()),
        gunpla_only: true,
        page,
        per_page: PER_PAGE,
    };

    let (items, total) = list_kits(&state.pool, &query)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(KitsListResponse {
        items,
        total,
        page,
        per_page: PER_PAGE,
    }))
}

async fn get_kit_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Kit>, (StatusCode, Json<ErrorBody>)> {
    match get_kit(&state.pool, id).await {
        Ok(Some(kit)) => Ok(Json(kit)),
        Ok(None) => Err((
            StatusCode::NOT_FOUND,
            Json(ErrorBody {
                error: "not found".to_string(),
            }),
        )),
        Err(_) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorBody {
                error: "internal error".to_string(),
            }),
        )),
    }
}

async fn list_kit_steps_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<Step>>, StatusCode> {
    match get_kit(&state.pool, id).await {
        Ok(Some(_)) => {}
        Ok(None) => return Err(StatusCode::NOT_FOUND),
        Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    }

    let steps = list_steps(&state.pool, id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(steps))
}

fn parse_page_png(page_file: &str) -> Option<i64> {
    let page_file = page_file.strip_suffix(".png")?;
    if page_file.is_empty() || !page_file.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    page_file.parse().ok()
}

fn data_pages_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/pages")
}

async fn serve_page_file(
    Path((kit_id, page_file)): Path<(String, String)>,
) -> Response {
    if !kit_id.bytes().all(|b| b.is_ascii_digit()) {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let Some(page_no) = parse_page_png(&page_file) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    let path = data_pages_root()
        .join(&kit_id)
        .join(format!("{page_no}.png"));

    let canonical = match path.canonicalize() {
        Ok(p) => p,
        Err(_) => return StatusCode::NOT_FOUND.into_response(),
    };

    let root = match data_pages_root().canonicalize() {
        Ok(r) => r,
        Err(_) => return StatusCode::NOT_FOUND.into_response(),
    };

    if !canonical.starts_with(&root) {
        return StatusCode::NOT_FOUND.into_response();
    }

    let bytes = match tokio::fs::read(&canonical).await {
        Ok(b) => b,
        Err(_) => return StatusCode::NOT_FOUND.into_response(),
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/png")
        .body(Body::from(bytes))
        .unwrap()
}