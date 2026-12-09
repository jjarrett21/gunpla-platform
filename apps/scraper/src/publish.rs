use anyhow::{bail, Context};
use gunpla_db::{
    list_steps, pages_for_kit, publish_kit, Page, PageImage, Step, StepImage,
};
use gunpla_store::{valid_key, Store};
use serde::Deserialize;
use serde_json::json;
use sqlx::PgPool;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

pub fn crop_script(repo_root: &Path) -> PathBuf {
    repo_root.join("tools/steps/crop_steps.py")
}

pub fn run_crop_steps(
    repo_root: &Path,
    out_dir: &Path,
    manifest_json: &str,
) -> anyhow::Result<String> {
    let script = crop_script(repo_root);
    let mut child = Command::new("uv")
        .args([
            "run",
            script.to_str().context("crop script path")?,
            out_dir.to_str().context("out dir path")?,
        ])
        .current_dir(repo_root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("spawn crop_steps.py")?;
    {
        use std::io::Write;
        let mut stdin = child.stdin.take().context("crop stdin")?;
        stdin
            .write_all(manifest_json.as_bytes())
            .context("write crop manifest")?;
    }
    let output = child.wait_with_output().context("wait on crop_steps.py")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("crop_steps.py failed: {stderr}");
    }
    String::from_utf8(output.stdout).context("crop stdout utf-8")
}

#[derive(Debug, Deserialize)]
struct CropStepRow {
    seq: i32,
    file: String,
    width: u32,
    height: u32,
    #[allow(dead_code)]
    hash8: String,
}

#[derive(Debug, Deserialize)]
struct CropPageRow {
    page_no: i64,
    file: String,
    width: u32,
    height: u32,
    #[allow(dead_code)]
    hash8: String,
}

#[derive(Debug, Deserialize)]
struct CropOutput {
    steps: Vec<CropStepRow>,
    pages: Vec<CropPageRow>,
}

pub fn build_crop_manifest(
    kit_id: i64,
    repo_root: &Path,
    pages: &[Page],
    steps: &[Step],
) -> anyhow::Result<serde_json::Value> {
    let mut pages_json = Vec::with_capacity(pages.len());
    for p in pages {
        let image_path = repo_root.join(&p.image_path);
        pages_json.push(json!({
            "page_no": p.page_no,
            "image_path": image_path.to_str().context("page image path utf-8")?,
        }));
    }

    let mut by_seq: BTreeMap<i32, (i64, Vec<serde_json::Value>)> = BTreeMap::new();
    for step in steps {
        let entry = by_seq.entry(step.seq).or_insert_with(|| (step.page_no, Vec::new()));
        if entry.0 != step.page_no {
            bail!("step seq {} spans multiple pages", step.seq);
        }
        entry.1.push(json!({
            "x": step.x,
            "y": step.y,
            "w": step.w,
            "h": step.h,
        }));
    }

    let steps_json: Vec<serde_json::Value> = by_seq
        .into_iter()
        .map(|(seq, (page_no, boxes))| {
            json!({
                "seq": seq,
                "page_no": page_no,
                "boxes": boxes,
            })
        })
        .collect();

    Ok(json!({
        "kit_id": kit_id,
        "pages": pages_json,
        "steps": steps_json,
    }))
}

async fn upload_cropped(
    store: &dyn Store,
    kit_id: i64,
    out_dir: &Path,
    crop: &CropOutput,
) -> anyhow::Result<(Vec<StepImage>, Vec<PageImage>)> {
    let mut step_images = Vec::with_capacity(crop.steps.len());
    for row in &crop.steps {
        let key = format!("kits/{kit_id}/{}", row.file);
        if !valid_key(kit_id, &key) {
            bail!("invalid object key {key}");
        }
        let bytes = tokio::fs::read(out_dir.join(&row.file))
            .await
            .with_context(|| format!("read cropped {}", row.file))?;
        store
            .put(&key, bytes, "image/webp")
            .await
            .with_context(|| format!("upload {key}"))?;
        step_images.push(StepImage {
            kit_id,
            seq: row.seq,
            width_px: row.width as i32,
            height_px: row.height as i32,
            object_key: key,
        });
    }

    let mut page_images = Vec::with_capacity(crop.pages.len());
    for row in &crop.pages {
        let key = format!("kits/{kit_id}/{}", row.file);
        if !valid_key(kit_id, &key) {
            bail!("invalid object key {key}");
        }
        let bytes = tokio::fs::read(out_dir.join(&row.file))
            .await
            .with_context(|| format!("read cropped {}", row.file))?;
        store
            .put(&key, bytes, "image/webp")
            .await
            .with_context(|| format!("upload {key}"))?;
        page_images.push(PageImage {
            kit_id,
            page_no: row.page_no,
            width_px: row.width as i32,
            height_px: row.height as i32,
            object_key: key,
        });
    }

    Ok((step_images, page_images))
}

async fn delete_stale_keys_async(store: &dyn Store, stale: &[String]) {
    for key in stale {
        if let Err(e) = store.delete(key).await {
            eprintln!("warning: failed to delete stale object {key}: {e:#}");
        }
    }
}

pub async fn publish_with_store(
    read_pool: &PgPool,
    publish_pool: &PgPool,
    repo_root: &Path,
    kit_id: i64,
    store: &dyn Store,
) -> anyhow::Result<()> {
    let pages = pages_for_kit(read_pool, kit_id).await?;
    if pages.is_empty() {
        bail!("kit {kit_id} has no pages");
    }
    let steps = list_steps(read_pool, kit_id).await?;
    if steps.is_empty() {
        bail!("kit {kit_id} has no steps");
    }

    let manifest = build_crop_manifest(kit_id, repo_root, &pages, &steps)?;
    let manifest_str = serde_json::to_string(&manifest).context("serialize crop manifest")?;

    let out_dir = tempfile::tempdir().context("temp crop dir")?;
    let crop_stdout = run_crop_steps(repo_root, out_dir.path(), &manifest_str)?;
    let crop: CropOutput = serde_json::from_str(&crop_stdout).context("parse crop output")?;

    let (step_images, page_images) =
        upload_cropped(store, kit_id, out_dir.path(), &crop).await?;

    let stale = publish_kit(
        publish_pool,
        kit_id,
        &pages,
        &steps,
        &step_images,
        &page_images,
    )
    .await?;

    delete_stale_keys_async(store, &stale).await;
    Ok(())
}

pub async fn run(read_pool: &PgPool, repo_root: &Path, kit_id: i64) -> anyhow::Result<()> {
    let publish_url = std::env::var("PUBLISH_DATABASE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .context("DATABASE_URL")?;
    let publish_pool = if publish_url == std::env::var("DATABASE_URL").unwrap_or_default() {
        read_pool.clone()
    } else {
        gunpla_db::connect(&publish_url).await?
    };
    let store = gunpla_store::store_from_env()?;
    publish_with_store(read_pool, &publish_pool, repo_root, kit_id, store.as_ref()).await
}

/// Test double: fails on the Nth `put` (1-based).
pub struct FailOnNthPut<S> {
    pub inner: S,
    pub fail_on: usize,
    counter: AtomicUsize,
}

impl<S> FailOnNthPut<S> {
    pub fn new(inner: S, fail_on: usize) -> Self {
        Self {
            inner,
            fail_on,
            counter: AtomicUsize::new(0),
        }
    }
}

#[async_trait::async_trait]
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