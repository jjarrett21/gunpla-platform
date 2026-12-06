use anyhow::{Context, bail};
use gunpla_db::{get_kit, replace_pages, upsert_kit, kits_needing_pages, Kit, Page};
use crate::http::Fetcher;
use image::image_dimensions;
use sqlx::PgPool;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("resolve repo root")
}

pub fn pdftoppm_path() -> anyhow::Result<()> {
    use std::process::Stdio;
    let status = Command::new("pdftoppm")
        .arg("-v")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .context("check pdftoppm")?;
    if status.success() || status.code() == Some(99) {
        Ok(())
    } else {
        bail!("install poppler: brew install poppler");
    }
}

pub fn render_pdf(
    pdf: &Path,
    out_dir: &Path,
) -> anyhow::Result<Vec<(i64, u32, u32, PathBuf)>> {
    pdftoppm_path()?;
    fs_create_dir_all(out_dir)?;

    let prefix = out_dir.join("p");
    let prefix_str = prefix.to_str().context("pdftoppm prefix path")?;

    let output = Command::new("pdftoppm")
        .args(["-r", "150", "-png", pdf.to_str().context("pdf path")?, prefix_str])
        .output()
        .context("run pdftoppm")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("pdftoppm failed: {stderr}");
    }

    let mut generated: Vec<PathBuf> = std::fs::read_dir(out_dir)
        .context("read out_dir")?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('p') && n.ends_with(".png"))
        })
        .collect();
    generated.sort();

    let mut result = Vec::new();

    for (idx, src) in generated.into_iter().enumerate() {
        let page_no = (idx + 1) as i64;
        let dest = out_dir.join(format!("{page_no}.png"));
        if dest != src {
            std::fs::rename(&src, &dest).context("rename page png")?;
        }
        let (width, height) = image_dimensions(&dest).context("read png dimensions")?;
        result.push((page_no, width, height, dest));
    }

    Ok(result)
}

fn fs_create_dir_all(path: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(path).context("create directory")?;
    Ok(())
}

pub struct PagesOpts {
    pub kit_id: Option<i64>,
    pub limit: Option<i64>,
}

pub async fn run(
    pool: &PgPool,
    fetcher: &Fetcher,
    opts: PagesOpts,
    repo_root: &Path,
) -> anyhow::Result<()> {
    let kits = if let Some(id) = opts.kit_id {
        let Some(kit) = get_kit(pool, id).await? else {
            bail!("kit {id} not found");
        };
        if kit.pdf_url.is_none() {
            println!("no manual");
            return Ok(());
        }
        vec![kit]
    } else {
        let limit = opts.limit.unwrap_or(10);
        kits_needing_pages(pool, limit).await?
    };

    for kit in kits {
        process_kit(pool, fetcher, repo_root, &kit).await?;
    }
    Ok(())
}

async fn process_kit(
    pool: &PgPool,
    fetcher: &Fetcher,
    repo_root: &Path,
    kit: &Kit,
) -> anyhow::Result<()> {
    let pdf_url = match &kit.pdf_url {
        Some(url) => url.clone(),
        None => {
            println!("no manual");
            return Ok(());
        }
    };

    let pdf_rel = format!("data/pdfs/{}.pdf", kit.id);
    let pdf_path = repo_root.join(&pdf_rel);
    if let Some(parent) = pdf_path.parent() {
        fs_create_dir_all(parent)?;
    }

    if !pdf_path.is_file() {
        match fetcher.get_bytes(&pdf_url).await? {
            Some(bytes) => std::fs::write(&pdf_path, bytes).context("write pdf")?,
            None => {
                let mut cleared = kit.clone();
                cleared.pdf_url = None;
                upsert_kit(pool, &cleared).await?;
                println!("pdf missing for kit {}", kit.id);
                return Ok(());
            }
        }
    }

    let pages_rel_dir = format!("data/pages/{}", kit.id);
    let pages_dir = repo_root.join(&pages_rel_dir);
    fs_create_dir_all(&pages_dir)?;

    let rendered = render_pdf(&pdf_path, &pages_dir)?;
    let pages: Vec<Page> = rendered
        .into_iter()
        .map(|(page_no, width, height, path)| {
            let image_path = path
                .strip_prefix(repo_root)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|_| path.to_string_lossy().into_owned());
            Page {
                kit_id: kit.id,
                page_no,
                width_px: width as i64,
                height_px: height as i64,
                image_path,
            }
        })
        .collect();

    replace_pages(pool, kit.id, &pages).await?;
    println!(
        "rendered {} pages for kit {}",
        pages.len(),
        kit.id
    );
    Ok(())
}