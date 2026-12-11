use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderName, HeaderValue, StatusCode, Uri},
    response::{IntoResponse, Json, Response},
    routing::get,
    Router,
};
use percent_encoding::percent_decode_str;
use chrono::{DateTime, Utc};
use gunpla_db::{build_data, get_kit, list_kits, list_steps, Kit, KitQuery, KitSort, Step};
use gunpla_store::{valid_key, Store};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::sync::Arc;
use tower_http::set_header::SetResponseHeaderLayer;

#[derive(Clone)]
pub struct AppState {
    pub pool: sqlx::PgPool,
    pub store: Arc<dyn Store>,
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
    manual: Option<String>,
    sort: Option<String>,
    ids: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct KitsListResponse {
    items: Vec<Kit>,
    total: i64,
    page: i64,
    per_page: i64,
    fuzzy: bool,
}

const IDS_PER_PAGE: i64 = 50;
const MAX_IDS: usize = 50;

fn parse_manual_only(manual: Option<&str>) -> bool {
    matches!(manual.map(str::trim), Some("1") | Some("true"))
}

fn parse_kit_sort(sort: Option<&str>) -> Result<Option<KitSort>, StatusCode> {
    match sort.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some("relevance") => Ok(Some(KitSort::Relevance)),
        Some("newest") => Ok(Some(KitSort::Newest)),
        Some(_) => Err(StatusCode::BAD_REQUEST),
    }
}

fn parse_ids(ids: Option<&str>) -> Result<Option<Vec<i64>>, StatusCode> {
    let Some(raw) = ids else {
        return Ok(None);
    };
    if raw.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut parsed = Vec::new();
    for part in raw.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(StatusCode::BAD_REQUEST);
        }
        let id: i64 = part.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
        parsed.push(id);
    }
    if parsed.len() > MAX_IDS {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(Some(parsed))
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

#[derive(Debug, Serialize)]
struct BoxOut {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[derive(Debug, Serialize)]
struct BuildStepOut {
    seq: i32,
    step_no: i64,
    page_no: i64,
    image_url: String,
    width: i32,
    height: i32,
    boxes: Vec<BoxOut>,
}

#[derive(Debug, Serialize)]
struct PageOut {
    image_url: String,
    width: i32,
    height: i32,
}

#[derive(Debug, Serialize)]
struct BuildResponse {
    kit: Kit,
    steps: Vec<BuildStepOut>,
    pages: BTreeMap<String, PageOut>,
}

const PER_PAGE: i64 = 24;
const MAX_QUERY_PARAM_LEN: usize = 200;
const ROBOTS_NOINDEX: &str = "noindex";
const CACHE_IMMUTABLE: &str = "public, max-age=31536000, immutable";

fn validate_optional_query_param(value: &str) -> Result<(), StatusCode> {
    if value.contains('\0') || value.chars().count() > MAX_QUERY_PARAM_LEN {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}

fn file_url(object_key: &str) -> String {
    format!("/files/{object_key}")
}

fn kit_id_from_object_key(key: &str) -> Option<i64> {
    let mut parts = key.split('/');
    if parts.next()? != "kits" {
        return None;
    }
    parts.next()?.parse().ok()
}

fn build_steps_response(steps: &[Step], step_images: &[gunpla_db::StepImage]) -> Vec<BuildStepOut> {
    let images: HashMap<i32, &gunpla_db::StepImage> =
        step_images.iter().map(|img| (img.seq, img)).collect();

    let mut seq_order = Vec::new();
    for row in steps {
        if seq_order.last() != Some(&row.seq) {
            seq_order.push(row.seq);
        }
    }

    seq_order
        .into_iter()
        .filter_map(|seq| {
            let rows: Vec<&Step> = steps.iter().filter(|s| s.seq == seq).collect();
            let header = rows.first()?;
            let image = images.get(&seq)?;
            Some(BuildStepOut {
                seq,
                step_no: header.step_no,
                page_no: header.page_no,
                image_url: file_url(&image.object_key),
                width: image.width_px,
                height: image.height_px,
                boxes: rows
                    .iter()
                    .map(|r| BoxOut {
                        x: r.x,
                        y: r.y,
                        w: r.w,
                        h: r.h,
                    })
                    .collect(),
            })
        })
        .collect()
}

fn object_key_from_uri(uri: &Uri) -> Option<String> {
    let path = uri.path();
    if path == "/files" {
        return None;
    }
    let raw = path.strip_prefix("/files/")?;
    if raw.is_empty() || raw.starts_with('/') || raw.starts_with("files/") {
        return None;
    }
    percent_decode_str(raw)
        .decode_utf8()
        .ok()
        .map(|key| key.into_owned())
}

fn files_noindex_layer() -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(
        HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static(ROBOTS_NOINDEX),
    )
}

fn files_router() -> Router<AppState> {
    Router::new()
        .route("/files", get(serve_object_file))
        .route("/files/", get(serve_object_file))
        .route("/files/*key", get(serve_object_file))
        .layer(files_noindex_layer())
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health_check))
        .route("/api/v1/kits", get(list_kits_handler))
        .route("/api/v1/kits/:id", get(get_kit_handler))
        .route("/api/v1/kits/:id/steps", get(list_kit_steps_handler))
        .route("/api/v1/kits/:id/build", get(get_kit_build_handler))
        .merge(files_router())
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
    if let Some(ref sort) = params.sort {
        validate_optional_query_param(sort)?;
    }
    if let Some(ref ids) = params.ids {
        validate_optional_query_param(ids)?;
    }

    let sort = parse_kit_sort(params.sort.as_deref())?;
    let ids = parse_ids(params.ids.as_deref())?;
    let manual_only = parse_manual_only(params.manual.as_deref());

    let (page, per_page) = if ids.is_some() {
        (1, IDS_PER_PAGE)
    } else {
        (params.page.unwrap_or(1).max(1), PER_PAGE)
    };

    let query = KitQuery {
        q: params.q.filter(|s| !s.is_empty()),
        grade: params.grade.filter(|s| !s.is_empty()),
        gunpla_only: true,
        manual_only,
        sort,
        ids,
        page,
        per_page,
    };

    let page_result = list_kits(&state.pool, &query)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(KitsListResponse {
        items: page_result.items,
        total: page_result.total,
        page,
        per_page,
        fuzzy: page_result.fuzzy,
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

async fn get_kit_build_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<BuildResponse>, StatusCode> {
    let built = build_data(&state.pool, id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let Some((kit, steps, step_images, page_images)) = built else {
        return Err(StatusCode::NOT_FOUND);
    };

    let steps_out = build_steps_response(&steps, &step_images);
    let mut pages = BTreeMap::new();
    for image in page_images {
        pages.insert(
            image.page_no.to_string(),
            PageOut {
                image_url: file_url(&image.object_key),
                width: image.width_px,
                height: image.height_px,
            },
        );
    }

    Ok(Json(BuildResponse {
        kit,
        steps: steps_out,
        pages,
    }))
}

async fn serve_object_file(State(state): State<AppState>, uri: Uri) -> Response {
    let Some(key) = object_key_from_uri(&uri) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let Some(kit_id) = kit_id_from_object_key(&key) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    if !valid_key(kit_id, &key) {
        return StatusCode::NOT_FOUND.into_response();
    }

    let bytes = match state.store.get(&key).await {
        Ok(Some(data)) => data,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/webp")
        .header(header::CACHE_CONTROL, CACHE_IMMUTABLE)
        .body(Body::from(bytes))
        .unwrap()
}