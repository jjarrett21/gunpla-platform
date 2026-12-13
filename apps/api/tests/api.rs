use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use chrono::Utc;
use gunpla_api::app;
use gunpla_db::{publish_kit, replace_steps, upsert_kit, Kit, PageImage, Step, StepImage};
use gunpla_store::{FsStore, Store};
use http_body_util::BodyExt;
use sqlx::PgPool;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tempfile::tempdir;
use tower::ServiceExt;

struct ObservingStore {
    gets: Arc<AtomicUsize>,
}

impl ObservingStore {
    fn new() -> (Self, Arc<AtomicUsize>) {
        let gets = Arc::new(AtomicUsize::new(0));
        (
            Self {
                gets: gets.clone(),
            },
            gets,
        )
    }
}

#[async_trait]
impl Store for ObservingStore {
    async fn put(&self, _key: &str, _bytes: Vec<u8>, _content_type: &str) -> anyhow::Result<()> {
        Ok(())
    }

    async fn get(&self, _key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        self.gets.fetch_add(1, Ordering::SeqCst);
        Ok(None)
    }

    async fn delete(&self, _key: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

struct FailGetStore;

#[async_trait]
impl Store for FailGetStore {
    async fn put(&self, _key: &str, _bytes: Vec<u8>, _content_type: &str) -> anyhow::Result<()> {
        Ok(())
    }

    async fn get(&self, _key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        Err(anyhow::anyhow!("store read failed"))
    }

    async fn delete(&self, _key: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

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
        step_count: 0,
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

async fn seed_acceptance_kits(pool: &PgPool) {
    let specs: [(i64, &str, Option<&str>, &str, Option<&str>); 10] = [
        (
            1,
            "ウイングガンダムゼロEW",
            Some("MG 1/100 WING GUNDAM ZERO EW"),
            "w1",
            Some("MG"),
        ),
        (2, "ザクII", Some("MG 1/100 ZAKU II Ver.2.0"), "z2", Some("MG")),
        (3, "ザクII HG", Some("HG 1/144 ZAKU II"), "z3", Some("HG")),
        (4, "HG 1/144 ガンダム・エアリアル", Some("HG 1/144 GUNDAM AERIAL"), "a4", Some("HG")),
        (
            5,
            "RX-78-2",
            Some("RG 1/144 RX-78-2 GUNDAM"),
            "rx5",
            Some("RG"),
        ),
        (
            6,
            "ストライクフリーダム",
            Some("HG 1/144 STRIKE FREEDOM GUNDAM"),
            "sf6",
            Some("HG"),
        ),
        (7, "νガンダム", Some("MG 1/100 ν GUNDAM Ver.Ka"), "nu7", Some("MG")),
        (
            8,
            "バルバトス",
            Some("HG 1/144 GUNDAM BARBATOS LUPUS"),
            "b8",
            Some("HG"),
        ),
        (
            9,
            "限定",
            Some("RG 1/144 THE GUNDAM BASE LIMITED RX-78-2 GUNDAM"),
            "gb9",
            Some("RG"),
        ),
        (
            10,
            "エアリアル改修型",
            Some("HG 1/144 GUNDAM AERIAL REBUILD"),
            "a10",
            Some("HG"),
        ),
    ];

    for (id, name, name_en, code, grade) in specs {
        let kit = Kit {
            id,
            name: name.to_string(),
            name_en: name_en.map(|s| s.to_string()),
            product_code: code.to_string(),
            brand: grade.unwrap_or("HG").to_string(),
            series: "series".to_string(),
            grade: grade.map(|s| s.to_string()),
            is_gunpla: true,
            release_date: Some(format!("2020-{id:02}")),
            image_url: format!("https://example.com/{id}.jpg"),
            pdf_url: None,
            page_count: None,
            crawled_at: Utc::now(),
            manual_ready_at: None,
            has_manual: false,
            step_count: 0,
        };
        upsert_kit(pool, &kit).await.unwrap();
    }

    sqlx::query(
        "UPDATE kits SET manual_ready_at = now() WHERE id BETWEEN 1 AND 9",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("UPDATE kits SET manual_ready_at = NULL WHERE id = 10")
        .execute(pool)
        .await
        .unwrap();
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

fn page_image(kit_id: i64, page_no: i64, key: &str) -> PageImage {
    PageImage {
        kit_id,
        page_no,
        width_px: 800,
        height_px: 1200,
        object_key: key.to_string(),
    }
}

async fn body_json(response: axum::response::Response) -> serde_json::Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

async fn body_bytes(response: axum::response::Response) -> Vec<u8> {
    response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec()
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
async fn list_supports_manual_filter(pool: PgPool) -> sqlx::Result<()> {
    seed_acceptance_kits(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .clone()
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
    assert_eq!(json["total"], 10);

    for manual in ["1", "true"] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/kits?manual={manual}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let json = body_json(response).await;
        assert_eq!(json["total"], 9);
        let ids: Vec<i64> = json["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k["id"].as_i64().unwrap())
            .collect();
        assert!(!ids.contains(&10));
    }
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn list_rejects_bad_sort(pool: PgPool) -> sqlx::Result<()> {
    seed(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/kits?sort=not-a-sort")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn list_rejects_empty_or_padded_sort_and_accepts_50_long_ids(
    pool: PgPool,
) -> sqlx::Result<()> {
    seed(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);
    let fifty: String = (5500..5550).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    for (uri, want) in [
        ("/api/v1/kits?sort=".to_string(), StatusCode::BAD_REQUEST),
        ("/api/v1/kits?sort=%20newest".to_string(), StatusCode::BAD_REQUEST),
        (format!("/api/v1/kits?ids={fifty}"), StatusCode::OK),
    ] {
        let response = router
            .clone()
            .oneshot(Request::builder().uri(&uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), want, "{uri}");
    }
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn list_rejects_more_than_50_ids(pool: PgPool) -> sqlx::Result<()> {
    seed(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let too_many: String = (1..=51).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/kits?ids={too_many}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/kits?ids=1,foo")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/kits?ids=")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn list_ids_returns_requested(pool: PgPool) -> sqlx::Result<()> {
    seed_acceptance_kits(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/kits?ids=3,8,999")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let json = body_json(response).await;
    assert_eq!(json["total"], 2);
    assert_eq!(json["page"], 1);
    assert_eq!(json["per_page"], 50);
    let mut ids: Vec<i64> = json["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["id"].as_i64().unwrap())
        .collect();
    ids.sort();
    assert_eq!(ids, vec![3, 8]);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn list_reports_fuzzy_flag(pool: PgPool) -> sqlx::Result<()> {
    seed_acceptance_kits(&pool).await;
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/api/v1/kits?q=barbatos%20lupis")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let json = body_json(response).await;
    assert_eq!(json["fuzzy"], true);
    assert_eq!(json["items"][0]["id"], 8);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn get_kit_includes_step_count(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 77_i64;
    upsert_kit(
        &pool,
        &sample_kit(kit_id, "step count kit", Some("Step Count Kit"), true),
    )
    .await
    .unwrap();
    let steps: Vec<Step> = (0..4)
        .map(|seq| step(kit_id, seq, 0, 1, (seq + 1) as i64))
        .collect();
    replace_steps(&pool, kit_id, &steps).await.unwrap();

    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/kits/{kit_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let json = body_json(response).await;
    assert_eq!(json["step_count"], 4);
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
    let page_images = vec![
        page_image(kit_id, 1, "kits/8801/pages/1-dddddddd.webp"),
        page_image(kit_id, 2, "kits/8801/pages/2-eeeeeeee.webp"),
    ];
    publish_kit(&pool, kit_id, &[], &steps, &step_images, &page_images)
        .await
        .unwrap();

    let (_dir, store) = temp_fs_store();
    let pool_for_count = pool.clone();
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
    let kit = gunpla_db::get_kit(&pool_for_count, kit_id).await.unwrap().unwrap();
    assert_eq!(kit.step_count, 3, "step_count must match the viewer's grouped steps");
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
    let pages = json["pages"].as_object().unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!(
        pages["1"]["image_url"],
        "/files/kits/8801/pages/1-dddddddd.webp"
    );
    assert_eq!(pages["2"]["width"], 800);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn build_404_when_published_under_threshold(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 8803_i64;
    upsert_kit(&pool, &sample_kit(kit_id, "two steps", None, true))
        .await
        .unwrap();

    let steps = vec![step(kit_id, 0, 0, 1, 1), step(kit_id, 1, 0, 1, 2)];
    let step_images = vec![
        step_image(kit_id, 0, "kits/8803/steps/0-aaaaaaaa.webp"),
        step_image(kit_id, 1, "kits/8803/steps/1-bbbbbbbb.webp"),
    ];
    publish_kit(&pool, kit_id, &[], &steps, &step_images, &[])
        .await
        .unwrap();

    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/kits/{kit_id}/build"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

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
        .expect("under-threshold kit in list");
    assert_eq!(item["has_manual"], false);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn files_streams_with_headers(pool: PgPool) -> sqlx::Result<()> {
    let (_dir, store) = temp_fs_store();
    let key = "kits/42/steps/1-abcdef12.webp";
    let payload = b"webp-bytes".to_vec();
    store
        .put(key, payload.clone(), "image/webp")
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
    assert_eq!(body_bytes(response).await, payload);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn files_rejects_traversal(pool: PgPool) -> sqlx::Result<()> {
    let (observing, gets) = ObservingStore::new();
    let store: Arc<dyn Store> = Arc::new(observing);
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
    assert_eq!(gets.load(Ordering::SeqCst), 0);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn files_store_get_error_has_noindex_no_cache(pool: PgPool) -> sqlx::Result<()> {
    let store: Arc<dyn Store> = Arc::new(FailGetStore);
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/files/kits/42/steps/1-abcdef12.webp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        response.headers().get("x-robots-tag").unwrap(),
        "noindex"
    );
    assert!(response.headers().get("cache-control").is_none());
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn files_rejects_double_slash_alias(pool: PgPool) -> sqlx::Result<()> {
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
                .uri("/files//kits/42/steps/1-abcdef12.webp")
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
async fn files_rejects_duplicate_files_prefix(pool: PgPool) -> sqlx::Result<()> {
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
                .uri("/files/files/kits/42/steps/1-abcdef12.webp")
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
async fn files_empty_key_returns_tagged_404(pool: PgPool) -> sqlx::Result<()> {
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    for uri in ["/files/", "/files"] {
        let response = router
            .clone()
            .oneshot(
                Request::builder().uri(uri).body(Body::empty()).unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "uri {uri}");
        assert_eq!(
            response.headers().get("x-robots-tag").unwrap(),
            "noindex"
        );
    }
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn files_invalid_utf8_percent_encoding_returns_404(pool: PgPool) -> sqlx::Result<()> {
    let (_dir, store) = temp_fs_store();
    let router = test_router(pool, store);

    let response = router
        .oneshot(
            Request::builder()
                .uri("/files/kits/42/steps/%FF-abcdef12.webp")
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