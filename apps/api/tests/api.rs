use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use gunpla_api::app;
use gunpla_db::{upsert_kit, Kit};
use http_body_util::BodyExt;
use sqlx::PgPool;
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

async fn body_json(response: axum::response::Response) -> serde_json::Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn list_kits_gunpla_only(pool: PgPool) -> sqlx::Result<()> {
    seed(&pool).await;
    let router = app(pool);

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
    let router = app(pool);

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
    let router = app(pool);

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
    let router = app(pool);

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
    let router = app(pool);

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
async fn dev_files_disabled(pool: PgPool) -> sqlx::Result<()> {
    seed(&pool).await;
    std::env::remove_var("GUNPLA_DEV_FILES");
    let router = app(pool);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/files/pages/1/1.png")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn dev_files_rejects_traversal(pool: PgPool) -> sqlx::Result<()> {
    seed(&pool).await;
    std::env::remove_var("GUNPLA_DEV_FILES");
    let router = app(pool);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/files/pages/..%2F/1.png")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(
        response.status() == StatusCode::NOT_FOUND || response.status() == StatusCode::BAD_REQUEST
    );
    Ok(())
}