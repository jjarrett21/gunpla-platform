use anyhow::bail;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use gunpla_db::{
    build_data, pages_for_kit, replace_pages, replace_steps, upsert_kit, Kit, Page, PageImage, Step,
    StepImage,
};
use gunpla_scraper::pages::repo_root;
use gunpla_scraper::publish::{kit_publish_lock_id, publish_with_store};
use gunpla_store::{FsStore, Store};
use sqlx::postgres::PgConnection;
use sqlx::{Connection, PgPool};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tempfile::{tempdir, TempDir};

#[test]
fn publish_rejects_target_url_without_complete_bucket_settings() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_gunpla-scraper"))
        .args(["publish", "--kit", "1"])
        .env_clear()
        .env("DATABASE_URL", "invalid-url")
        .env("PUBLISH_DATABASE_URL", "postgres:///gunpla_catalog")
        .env("BUCKET_NAME", "")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("BUCKET_NAME"), "{stderr}");
}

#[test]
fn publish_rejects_bucket_settings_without_target_url() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_gunpla-scraper"))
        .args(["publish", "--kit", "1"])
        .env_clear()
        .env("DATABASE_URL", "invalid-url")
        .env("BUCKET_REGION", "")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("PUBLISH_DATABASE_URL is required"), "{stderr}");
}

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
        step_count: 0,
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

async fn write_test_page(path: &Path, color: [u8; 4]) {
    let img = image::RgbaImage::from_pixel(400, 600, image::Rgba(color));
    img.save(path).expect("write page png");
}

/// Synthetic page PNG in a private tempdir; `Page.image_path` is absolute.
struct SeededKit {
    #[allow(dead_code)]
    _fixture: TempDir,
    page_path: PathBuf,
}

async fn seed_publishable_kit(pool: &PgPool, kit_id: i64) -> SeededKit {
    let fixture = tempdir().unwrap();
    let page_path = fixture.path().join("1.png");
    write_test_page(&page_path, [200, 200, 200, 255]).await;
    upsert_kit(pool, &sample_kit(kit_id)).await.unwrap();
    replace_pages(
        pool,
        kit_id,
        &[Page {
            kit_id,
            page_no: 1,
            width_px: 400,
            height_px: 600,
            image_path: page_path.to_string_lossy().into_owned(),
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
    SeededKit {
        _fixture: fixture,
        page_path,
    }
}

struct PublishedSnapshot {
    pages: Vec<Page>,
    steps: Vec<Step>,
    step_images: Vec<StepImage>,
    page_images: Vec<PageImage>,
    manual_ready_at: Option<DateTime<Utc>>,
    object_bytes: HashMap<String, Vec<u8>>,
}

async fn snapshot_published(pool: &PgPool, store: &FsStore, kit_id: i64) -> PublishedSnapshot {
    let pages = pages_for_kit(pool, kit_id).await.unwrap();
    let built = build_data(pool, kit_id).await.unwrap().expect("published kit");
    let mut object_bytes = HashMap::new();
    for img in &built.2 {
        object_bytes.insert(
            img.object_key.clone(),
            store.get(&img.object_key).await.unwrap().expect("step object"),
        );
    }
    for img in &built.3 {
        object_bytes.insert(
            img.object_key.clone(),
            store.get(&img.object_key).await.unwrap().expect("page object"),
        );
    }
    PublishedSnapshot {
        pages,
        steps: built.1,
        step_images: built.2,
        page_images: built.3,
        manual_ready_at: built.0.manual_ready_at,
        object_bytes,
    }
}

fn assert_pages_equal(a: &[Page], b: &[Page]) {
    assert_eq!(a.len(), b.len());
    for (left, right) in a.iter().zip(b) {
        assert_eq!(left.kit_id, right.kit_id);
        assert_eq!(left.page_no, right.page_no);
        assert_eq!(left.width_px, right.width_px);
        assert_eq!(left.height_px, right.height_px);
        assert_eq!(left.image_path, right.image_path);
    }
}

/// Fails on the Nth `put` (1-based).
struct FailOnNthPut<S> {
    inner: S,
    fail_on: usize,
    counter: AtomicUsize,
}

impl<S> FailOnNthPut<S> {
    fn new(inner: S, fail_on: usize) -> Self {
        Self {
            inner,
            fail_on,
            counter: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl<S: Store + Send + Sync> Store for FailOnNthPut<S> {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> anyhow::Result<()> {
        let n = self.counter.fetch_add(1, Ordering::SeqCst) + 1;
        if n == self.fail_on {
            bail!("injected upload failure on put #{n}");
        }
        self.inner.put(key, bytes, content_type).await
    }

    async fn get(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        self.inner.get(key).await
    }

    async fn delete(&self, key: &str) -> anyhow::Result<()> {
        self.inner.delete(key).await
    }
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn publish_writes_objects_and_rows(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9201_i64;
    let _seed = seed_publishable_kit(&pool, kit_id).await;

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
    assert_eq!(count, 3);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn publish_blocks_while_kit_lock_held_externally(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9202_i64;
    let _seed = seed_publishable_kit(&pool, kit_id).await;
    let repo_root = repo_root();
    let store_dir = tempdir().unwrap();
    let store = FsStore {
        root: store_dir.path().to_path_buf(),
    };

    let lock_id = kit_publish_lock_id(kit_id);
    let mut holder = PgConnection::connect_with(pool.connect_options().as_ref()).await?;
    sqlx::query("SELECT pg_advisory_lock($1::bigint)")
        .bind(lock_id)
        .execute(&mut holder)
        .await?;

    let publish = tokio::spawn(async move {
        publish_with_store(&pool, &pool, &repo_root, kit_id, &store).await
    });

    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                r#"
                SELECT EXISTS (
                    SELECT 1 FROM pg_locks
                    WHERE locktype = 'advisory'
                      AND database = (SELECT oid FROM pg_database WHERE datname = current_database())
                      AND objsubid = 1
                      AND pid <> pg_backend_pid()
                      AND NOT granted
                      AND classid::bigint = (($1::bigint >> 32) & 4294967295)
                      AND objid::bigint = ($1::bigint & 4294967295)
                )
                "#,
            )
            .bind(lock_id)
            .fetch_one(&mut holder)
            .await?;
            if waiting {
                return Ok::<_, sqlx::Error>(());
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("publisher should appear in pg_locks waiting for the kit lock")?;

    assert!(
        store_dir.path().read_dir().unwrap().next().is_none(),
        "publisher must not write objects before acquiring the kit lock"
    );

    holder.close().await?;
    tokio::time::timeout(Duration::from_secs(30), publish)
        .await
        .expect("publisher should finish after the holder closes")
        .expect("publisher task should finish without panicking")
        .expect("publish succeeds after external lock released");
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn republish_retains_stale_objects(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9105_i64;
    let seed = seed_publishable_kit(&pool, kit_id).await;
    let repo_root = repo_root();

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
        .chain(first.3.iter().map(|i| i.object_key.clone()))
        .collect();

    write_test_page(&seed.page_path, [50, 100, 150, 255]).await;

    publish_with_store(&pool, &pool, &repo_root, kit_id, &store)
        .await
        .unwrap();
    let second = build_data(&pool, kit_id).await.unwrap().unwrap();
    let keys_after: std::collections::HashSet<String> = second
        .2
        .iter()
        .map(|i| i.object_key.clone())
        .chain(second.3.iter().map(|i| i.object_key.clone()))
        .collect();
    assert_eq!(keys_before.len(), 4);
    assert!(keys_before.is_disjoint(&keys_after));
    for stale in &keys_before {
        assert!(store.get(stale).await.unwrap().is_some(), "{stale}");
    }
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn failed_upload_keeps_previous_version(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9106_i64;
    let seed = seed_publishable_kit(&pool, kit_id).await;
    let repo_root = repo_root();

    let store_dir = tempdir().unwrap();
    let inner = FsStore {
        root: store_dir.path().to_path_buf(),
    };

    publish_with_store(&pool, &pool, &repo_root, kit_id, &inner)
        .await
        .unwrap();
    let before = snapshot_published(&pool, &inner, kit_id).await;

    write_test_page(&seed.page_path, [50, 100, 150, 255]).await;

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

    let after = snapshot_published(&pool, &inner, kit_id).await;
    assert_pages_equal(&after.pages, &before.pages);
    assert_eq!(
        serde_json::to_value(&after.steps).unwrap(),
        serde_json::to_value(&before.steps).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&after.step_images).unwrap(),
        serde_json::to_value(&before.step_images).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&after.page_images).unwrap(),
        serde_json::to_value(&before.page_images).unwrap()
    );
    assert_eq!(after.manual_ready_at, before.manual_ready_at);
    assert_eq!(after.object_bytes, before.object_bytes);
    Ok(())
}
