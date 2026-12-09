use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use gunpla_api::app;
use gunpla_db::{publish_kit, upsert_kit, Kit, Step, StepImage};
use gunpla_store::{FsStore, Store};
use http_body_util::BodyExt;
use sqlx::PgPool;
use std::sync::Arc;
use tempfile::tempdir;
use tower::ServiceExt;

fn sample_kit(id: i64, name: &str, name_en: Option<&str>, is_gunpla: bool) -> Kit {
    Kit {
        id,
        name: name.to_string(),
        name_en: name_en.map(|s| s.to_string()),
        product_code: format!("code-{id}"),
        brand: "MG".to_string(),
        series: if is_gunpla {
            "機動戦士ガンダム".to_string()
        } else {
            "その他".to_string()
        },
        grade: Some("MG".to_string()),
        is_gunpla,
        release_date: Some("2026-09".to_string()),
        image_url: format!("https://bandai-hobby.net/images/{id}.jpg"),
        pdf_url: Some(format!("https://manual.bandai-hobby.net/pdf/{id}.pdf")),
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
    }
}

fn test_router(pool: PgPool, store: Arc<dyn Store>) -> axum::Router {
    app(pool, store)
}

fn temp_fs_store() -> (tempfile::TempDir, Arc<dyn Store>) {
    let dir = tempdir().unwrap();
    let store: Arc<dyn Store> = Arc::new(FsStore {
        root: dir.path().to_path_buf(),
    });
    (dir, store)
}

async fn seed(pool: &PgPool) -> i64 {
    let zaku = sample_kit(
        5545,
        "MG 1/100 ブレイズザクファントム",
        Some("MG Blaze Zaku Phantom"),
        true,
    );
    let other = sample_kit(1001, "HG Gundam", Some("HG Gundam"), true);
    let keroro = sample_kit(5019, "HG Keroro", None, false);
    upsert_kit(pool, &zaku).await.unwrap();
    upsert_kit(pool, &other).await.unwrap();
    upsert_kit(pool, &keroro).await.unwrap();
    zaku.id
}

fn step(kit_id: i64, seq: i32, part: i16, page_no: i64, step_no: i64) -> Step {
    Step {
        kit_id,
        seq,
        part,
        step_no,
        page_no,
        x: 0.1 * (part as f64 + 1.0),
        y: 0.2,
        w: 0.3,
        h: 0.4,
        confidence: 0.9,
        model: "cv".to_string(),
    }
}

fn step_image(kit_id: i64, seq: i32, key: &str) -> StepImage {
    StepImage {
        kit_id,
        seq,
        width_px: 100,
        height_px: 200,
        object_key: key.to_string(),
    }
}

async fn body_json(response: axum::response::Response) -> serde_json::Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn list_kits_gunpla_only(pool: PgPool) -> sqlx::Result<()> {
    seed(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/kits")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let json = body_json(response).await;
    assert_eq!(json["total"], 2);
    assert_eq!(json["per_page"], 24);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn list_kits_search_zaku(pool: PgPool) -> sqlx::Result<()> {
    seed(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/kits?q=zaku")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let json = body_json(response).await;
    assert_eq!(json["total"], 1);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn get_kit_not_found(pool: PgPool) -> sqlx::Result<()> {
    seed(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/kits/999")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn kit_steps_empty(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = seed(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/kits/{kit_id}/steps"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let json = body_json(response).await;
    assert!(json.as_array().unwrap().is_empty());
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn list_kits_rejects_bad_query_params(pool: PgPool) -> sqlx::Result<()> {
    seed(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let long_q = "a".repeat(201);
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/kits?q={long_q}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/kits?q=foo%00bar")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn build_404_when_not_ready(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = seed(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/kits/{kit_id}/build"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn build_returns_ordered_steps_with_boxes(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 8801_i64;
    upsert_kit(&pool, &sample_kit(kit_id, "ready kit", None, true))
        .await
        .unwrap();

    let steps = vec![
        step(kit_id, 0, 0, 1, 3),
        step(kit_id, 0, 1, 1, 3),
        step(kit_id, 1, 0, 1, 4),
        step(kit_id, 2, 0, 2, 5),
    ];
    let step_images = vec![
        step_image(kit_id, 0, "kits/8801/steps/0-aaaaaaaa.webp"),
        step_image(kit_id, 1, "kits/8801/steps/1-bbbbbbbb.webp"),
        step_image(kit_id, 2, "kits/8801/steps/2-cccccccc.webp"),
    ];
    publish_kit(&pool, kit_id, &[], &steps, &step_images, &[])
        .await
        .unwrap();

    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/kits/{kit_id}/build"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let json = body_json(response).await;
    let steps_json = json["steps"].as_array().unwrap();
    assert_eq!(steps_json.len(), 3);
    assert_eq!(steps_json[0]["seq"], 0);
    assert_eq!(steps_json[1]["seq"], 1);
    assert_eq!(steps_json[2]["seq"], 2);
    assert_eq!(steps_json[0]["step_no"], 3);
    assert_eq!(
        steps_json[0]["image_url"],
        "/files/kits/8801/steps/0-aaaaaaaa.webp"
    );
    let boxes = steps_json[0]["boxes"].as_array().unwrap();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0]["x"], 0.1);
    assert_eq!(boxes[1]["x"], 0.2);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn files_streams_with_headers(pool: PgPool) -> sqlx::Result<()> {
    let (_dir, store) = temp_fs_store();
    let key = "kits/42/steps/1-abcdef12.webp";
    store
        .put(key, b"webp-bytes".to_vec(), "image/webp")
        .await
        .unwrap();

    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri(format!("/files/{key}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get("content-type").unwrap(),
        "image/webp"
    );
    assert_eq!(
        response.headers().get("cache-control").unwrap(),
        "public, max-age=31536000, immutable"
    );
    assert_eq!(
        response.headers().get("x-robots-tag").unwrap(),
        "noindex"
    );
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn files_rejects_traversal(pool: PgPool) -> sqlx::Result<()> {
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/files/kits/1/../2/steps/1-abcdef12.webp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        response.headers().get("x-robots-tag").unwrap(),
        "noindex"
    );
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn kit_list_has_manual_flag(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 8802_i64;
    upsert_kit(&pool, &sample_kit(kit_id, "manual ready", None, true))
        .await
        .unwrap();

    let steps = vec![
        step(kit_id, 0, 0, 1, 1),
        step(kit_id, 1, 0, 1, 2),
        step(kit_id, 2, 0, 2, 3),
    ];
    let step_images = vec![
        step_image(kit_id, 0, "kits/8802/steps/0-aaaaaaaa.webp"),
        step_image(kit_id, 1, "kits/8802/steps/1-bbbbbbbb.webp"),
        step_image(kit_id, 2, "kits/8802/steps/2-cccccccc.webp"),
    ];
    publish_kit(&pool, kit_id, &[], &steps, &step_images, &[])
        .await
        .unwrap();

    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/kits")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let json = body_json(response).await;
    let item = json["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["id"] == kit_id)
        .expect("published kit in list");
    assert_eq!(item["has_manual"], true);
    Ok(())
}