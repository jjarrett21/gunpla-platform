use chrono::Utc;
use gunpla_db::{
    build_data, pages_for_kit, replace_pages, replace_steps, upsert_kit, Kit, Page, Step,
};
use gunpla_scraper::pages::repo_root;
use gunpla_scraper::publish::{publish_with_store, FailOnNthPut};
use gunpla_store::{FsStore, Store};
use sqlx::PgPool;
use std::path::PathBuf;
use tempfile::tempdir;

fn sample_kit(id: i64) -> Kit {
    Kit {
        id,
        name: "test kit".to_string(),
        name_en: None,
        product_code: format!("code-{id}"),
        brand: "MG".to_string(),
        series: "機動戦士ガンダム".to_string(),
        grade: Some("MG".to_string()),
        is_gunpla: true,
        release_date: None,
        image_url: format!("https://example.com/{id}.jpg"),
        pdf_url: Some(format!("https://manual.example/{id}.pdf")),
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
    }
}

fn step(kit_id: i64, seq: i32, page_no: i64, step_no: i64, x: f64) -> Step {
    Step {
        kit_id,
        seq,
        part: 0,
        step_no,
        page_no,
        x,
        y: 0.1,
        w: 0.25,
        h: 0.25,
        confidence: 0.9,
        model: "cv".to_string(),
    }
}

async fn write_test_page(path: &PathBuf) {
    let img = image::RgbaImage::from_pixel(400, 600, image::Rgba([200, 200, 200, 255]));
    img.save(path).expect("write page png");
}

async fn seed_publishable_kit(pool: &PgPool, kit_id: i64, repo_root: &PathBuf) -> PathBuf {
    upsert_kit(pool, &sample_kit(kit_id)).await.unwrap();
    let pages_dir = repo_root.join(format!("data/pages/test-publish-{kit_id}"));
    tokio::fs::create_dir_all(&pages_dir).await.unwrap();
    let page_path = pages_dir.join("1.png");
    write_test_page(&page_path).await;
    let rel = page_path
        .strip_prefix(repo_root)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    replace_pages(
        pool,
        kit_id,
        &[Page {
            kit_id,
            page_no: 1,
            width_px: 400,
            height_px: 600,
            image_path: rel,
        }],
    )
    .await
    .unwrap();
    let steps = vec![
        step(kit_id, 0, 1, 1, 0.1),
        step(kit_id, 1, 1, 2, 0.4),
        step(kit_id, 2, 1, 3, 0.7),
    ];
    replace_steps(pool, kit_id, &steps).await.unwrap();
    page_path
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn publish_writes_objects_and_rows(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 67_i64;
    let pages = pages_for_kit(&pool, kit_id).await.unwrap();
    if pages.is_empty() {
        eprintln!("skip publish_writes_objects_and_rows: kit 67 has no pages");
        return Ok(());
    }

    let repo_root = repo_root();
    let store_dir = tempdir().unwrap();
    let store = FsStore {
        root: store_dir.path().to_path_buf(),
    };

    publish_with_store(&pool, &pool, &repo_root, kit_id, &store)
        .await
        .unwrap();

    let built = build_data(&pool, kit_id).await.unwrap();
    assert!(built.is_some());

    let steps_dir = store_dir.path().join(format!("kits/{kit_id}/steps"));
    let mut count = 0usize;
    let mut rd = tokio::fs::read_dir(&steps_dir).await.unwrap();
    while let Some(entry) = rd.next_entry().await.unwrap() {
        if entry.path().extension().is_some_and(|e| e == "webp") {
            count += 1;
        }
    }
    assert!(count >= 3, "expected step webp files in store");
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn republish_deletes_stale_objects(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9105_i64;
    let repo_root = repo_root();
    let _page_path = seed_publishable_kit(&pool, kit_id, &repo_root).await;

    let store_dir = tempdir().unwrap();
    let store = FsStore {
        root: store_dir.path().to_path_buf(),
    };

    publish_with_store(&pool, &pool, &repo_root, kit_id, &store)
        .await
        .unwrap();
    let first = build_data(&pool, kit_id).await.unwrap().unwrap();
    let keys_before: std::collections::HashSet<String> = first
        .2
        .iter()
        .map(|i| i.object_key.clone())
        .collect();

    let steps = vec![
        step(kit_id, 0, 1, 1, 0.55),
        step(kit_id, 1, 1, 2, 0.05),
        step(kit_id, 2, 1, 3, 0.75),
    ];
    replace_steps(&pool, kit_id, &steps).await.unwrap();

    publish_with_store(&pool, &pool, &repo_root, kit_id, &store)
        .await
        .unwrap();
    let second = build_data(&pool, kit_id).await.unwrap().unwrap();
    let keys_after: std::collections::HashSet<String> = second
        .2
        .iter()
        .map(|i| i.object_key.clone())
        .collect();
    assert_ne!(keys_before, keys_after);
    for removed in keys_before.difference(&keys_after) {
        assert!(store.get(removed).await.unwrap().is_none());
    }
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn failed_upload_keeps_previous_version(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9106_i64;
    let repo_root = repo_root();
    let _page_path = seed_publishable_kit(&pool, kit_id, &repo_root).await;

    let store_dir = tempdir().unwrap();
    let inner = FsStore {
        root: store_dir.path().to_path_buf(),
    };

    publish_with_store(&pool, &pool, &repo_root, kit_id, &inner)
        .await
        .unwrap();
    let before = build_data(&pool, kit_id).await.unwrap().unwrap();
    let keys_before: Vec<String> = before.2.iter().map(|i| i.object_key.clone()).collect();

    let failing = FailOnNthPut::new(
        FsStore {
            root: store_dir.path().to_path_buf(),
        },
        2,
    );
    let err = publish_with_store(&pool, &pool, &repo_root, kit_id, &failing)
        .await
        .unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("injected upload failure"),
        "unexpected error: {msg}"
    );

    let after = build_data(&pool, kit_id).await.unwrap().unwrap();
    assert_eq!(
        after.2.iter().map(|i| i.object_key.clone()).collect::<Vec<_>>(),
        keys_before
    );
    for key in &keys_before {
        assert!(inner.get(key).await.unwrap().is_some());
    }
    Ok(())
}