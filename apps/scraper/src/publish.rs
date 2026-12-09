use anyhow::{bail, Context};
use gunpla_db::{
    list_steps, pages_for_kit, publish_kit, Page, PageImage, Step, StepImage,
};
use gunpla_store::{valid_key, Store};
use serde::Deserialize;
use serde_json::json;
use sqlx::postgres::PgConnection;
use sqlx::{Connection, PgPool};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// XOR mask for `pg_advisory_lock($1::bigint)`; combined with `kit_id` at runtime.
pub const KIT_PUBLISH_LOCK_BASE: i64 = 0x675F_5F70_7562_6C69; // "g_publi"

pub fn kit_publish_lock_id(kit_id: i64) -> i64 {
    KIT_PUBLISH_LOCK_BASE ^ kit_id
}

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
        let image_path = if Path::new(&p.image_path).is_absolute() {
            PathBuf::from(&p.image_path)
        } else {
            repo_root.join(&p.image_path)
        };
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

async fn object_key_still_referenced(pool: &PgPool, key: &str) -> anyhow::Result<bool> {
    let referenced: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM step_images WHERE object_key = $1
        ) OR EXISTS (
            SELECT 1 FROM page_images WHERE object_key = $1
        )
        "#,
    )
    .bind(key)
    .fetch_one(pool)
    .await?;
    Ok(referenced)
}

async fn lock_session_holds_publish_lock(
    lock_conn: &mut PgConnection,
    kit_id: i64,
) -> anyhow::Result<bool> {
    let lock_id = kit_publish_lock_id(kit_id);
    let held: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM pg_locks
            WHERE locktype = 'advisory'
              AND objsubid = 1
              AND pid = pg_backend_pid()
              AND granted
              AND classid::bigint = (($1::bigint >> 32) & 4294967295)
              AND objid::bigint = ($1::bigint & 4294967295)
        )
        "#,
    )
    .bind(lock_id)
    .fetch_one(lock_conn)
    .await?;
    Ok(held)
}

async fn delete_stale_keys_async(
    publish_pool: &PgPool,
    lock_conn: &mut PgConnection,
    kit_id: i64,
    store: &dyn Store,
    stale: &[String],
) {
    if stale.is_empty() {
        return;
    }
    match lock_session_holds_publish_lock(lock_conn, kit_id).await {
        Ok(true) => {}
        Ok(false) => {
            eprintln!(
                "warning: skipping stale-object cleanup for kit {kit_id}: publish lock no longer held on lock session"
            );
            return;
        }
        Err(e) => {
            eprintln!(
                "warning: skipping stale-object cleanup for kit {kit_id}: cannot verify publish lock: {e:#}"
            );
            return;
        }
    }

    for key in stale {
        match object_key_still_referenced(publish_pool, key).await {
            Ok(true) => {
                eprintln!("warning: skipping stale delete for {key}: object still referenced in database");
                continue;
            }
            Ok(false) => {}
            Err(e) => {
                eprintln!("warning: skipping stale delete for {key}: {e:#}");
                continue;
            }
        }
        if let Err(e) = store.delete(key).await {
            eprintln!("warning: failed to delete stale object {key}: {e:#}");
        }
    }
}

pub async fn try_acquire_kit_publish_lock(
    conn: &mut PgConnection,
    kit_id: i64,
) -> anyhow::Result<bool> {
    let lock_id = kit_publish_lock_id(kit_id);
    let row: (bool,) = sqlx::query_as("SELECT pg_try_advisory_lock($1::bigint)")
        .bind(lock_id)
        .fetch_one(conn)
        .await?;
    Ok(row.0)
}

async fn acquire_kit_publish_lock(conn: &mut PgConnection, kit_id: i64) -> anyhow::Result<()> {
    let lock_id = kit_publish_lock_id(kit_id);
    sqlx::query("SELECT pg_advisory_lock($1::bigint)")
        .bind(lock_id)
        .execute(conn)
        .await?;
    Ok(())
}

async fn release_kit_publish_lock(conn: &mut PgConnection, kit_id: i64) -> anyhow::Result<()> {
    let lock_id = kit_publish_lock_id(kit_id);
    sqlx::query("SELECT pg_advisory_unlock($1::bigint)")
        .bind(lock_id)
        .execute(conn)
        .await?;
    Ok(())
}

async fn publish_inner(
    read_pool: &PgPool,
    publish_pool: &PgPool,
    repo_root: &Path,
    kit_id: i64,
    store: &dyn Store,
) -> anyhow::Result<Vec<String>> {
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

    Ok(stale)
}

pub async fn publish_with_store(
    read_pool: &PgPool,
    publish_pool: &PgPool,
    repo_root: &Path,
    kit_id: i64,
    store: &dyn Store,
) -> anyhow::Result<()> {
    let mut lock_conn =
        PgConnection::connect_with(publish_pool.connect_options().as_ref())
            .await
            .context("connect publish lock session")?;
    acquire_kit_publish_lock(&mut lock_conn, kit_id).await?;

    let result = publish_inner(read_pool, publish_pool, repo_root, kit_id, store).await;

    if let Ok(ref stale) = result {
        delete_stale_keys_async(publish_pool, &mut lock_conn, kit_id, store, stale).await;
    }

    if let Err(e) = release_kit_publish_lock(&mut lock_conn, kit_id).await {
        eprintln!("warning: failed to release kit publish lock for {kit_id}: {e:#}");
    }
    if let Err(e) = lock_conn.close().await {
        eprintln!("warning: failed to close publish lock session for kit {kit_id}: {e:#}");
    }

    result.map(|_| ())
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
    publish_with_store(
        read_pool,
        &publish_pool,
        repo_root,
        kit_id,
        store.as_ref(),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = false)]
    async fn lock_probe_accepts_high_bits_in_both_key_halves(pool: PgPool) -> anyhow::Result<()> {
        let kit_id = i64::MIN + (1_i64 << 31);
        let lock_id = kit_publish_lock_id(kit_id) as u64;
        assert!((lock_id >> 32) > (1_u64 << 31));
        assert!((lock_id & 0xffff_ffff) > (1_u64 << 31));

        let mut conn = PgConnection::connect_with(pool.connect_options().as_ref()).await?;
        acquire_kit_publish_lock(&mut conn, kit_id).await?;
        assert!(lock_session_holds_publish_lock(&mut conn, kit_id).await?);
        conn.close().await?;
        Ok(())
    }
}
