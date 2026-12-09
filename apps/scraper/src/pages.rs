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

/// Parses `p-NNN.png` / `p-NN.png` style names emitted by pdftoppm.
pub fn pdftoppm_page_number(file_name: &str) -> Option<i64> {
    let stem = file_name.strip_suffix(".png")?;
    let rest = stem.strip_prefix('p')?;
    let num = rest.strip_prefix('-').unwrap_or(rest);
    if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    num.parse().ok()
}

pub fn validate_page_sequence(page_numbers: &[i64]) -> anyhow::Result<()> {
    if page_numbers.is_empty() {
        bail!("pdf produced no page images");
    }
    for (expected, &got) in page_numbers.iter().enumerate() {
        let want = (expected + 1) as i64;
        if got != want {
            bail!("expected page image {want}, got {got}");
        }
    }
    Ok(())
}

fn clear_render_dir(out_dir: &Path) -> anyhow::Result<()> {
    if out_dir.is_dir() {
        for entry in std::fs::read_dir(out_dir).context("read render dir")? {
            let entry = entry.context("read render dir entry")?;
            let path = entry.path();
            if path.is_file() {
                std::fs::remove_file(&path).context("clear stale render file")?;
            }
        }
    } else {
        std::fs::create_dir_all(out_dir).context("create render dir")?;
    }
    Ok(())
}

pub fn render_pdf(
    pdf: &Path,
    out_dir: &Path,
) -> anyhow::Result<Vec<(i64, u32, u32, PathBuf)>> {
    pdftoppm_path()?;
    clear_render_dir(out_dir)?;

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

    let mut generated: Vec<(i64, PathBuf)> = std::fs::read_dir(out_dir)
        .context("read out_dir")?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('p') && n.ends_with(".png"))
        })
        .filter_map(|p| {
            let name = p.file_name()?.to_str()?;
            pdftoppm_page_number(name).map(|page_no| (page_no, p))
        })
        .collect();
    generated.sort_by_key(|(n, _)| *n);

    let page_numbers: Vec<i64> = generated.iter().map(|(n, _)| *n).collect();
    validate_page_sequence(&page_numbers)?;

    let mut result = Vec::new();

    for (page_no, src) in generated {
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

fn write_pdf_atomic(final_path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let parent = final_path
        .parent()
        .context("pdf parent directory")?;
    fs_create_dir_all(parent)?;
    let temp_path = parent.join(format!(
        ".{}.pdf.part",
        final_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("kit")
    ));
    std::fs::write(&temp_path, bytes).context("write pdf temp file")?;
    std::fs::rename(&temp_path, final_path).context("rename pdf into place")?;
    Ok(())
}

async fn ensure_pdf(
    fetcher: &Fetcher,
    pdf_url: &str,
    pdf_path: &Path,
) -> anyhow::Result<bool> {
    if pdf_path.is_file() {
        return Ok(true);
    }

    match fetcher.get_bytes(pdf_url).await? {
        Some(bytes) => {
            write_pdf_atomic(pdf_path, &bytes)?;
            Ok(true)
        }
        None => Ok(false),
    }
}

async fn try_render_with_redownload(
    fetcher: &Fetcher,
    pdf_url: &str,
    pdf_path: &Path,
    pages_dir: &Path,
) -> anyhow::Result<Vec<(i64, u32, u32, PathBuf)>> {
    match render_pdf(pdf_path, pages_dir) {
        Ok(v) => return Ok(v),
        Err(e) => eprintln!("render failed for {}: {e:#}", pdf_path.display()),
    }

    if pdf_path.is_file() {
        std::fs::remove_file(pdf_path).context("remove bad cached pdf")?;
    }

    let bytes = fetcher
        .get_bytes(pdf_url)
        .await
        .context("re-download pdf after render failure")?;
    let Some(bytes) = bytes else {
        bail!("pdf missing on re-download");
    };
    write_pdf_atomic(pdf_path, &bytes)?;
    render_pdf(pdf_path, pages_dir)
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
    let single_kit = opts.kit_id.is_some();
    let kits = if let Some(id) = opts.kit_id {
        let Some(kit) = get_kit(pool, id).await? else {
            bail!("kit {id} not found");
        };
        if kit.pdf_url.is_none() {
            bail!("no manual for kit {id}");
        }
        vec![kit]
    } else {
        let limit = opts.limit.unwrap_or(10);
        kits_needing_pages(pool, limit).await?
    };

    for kit in kits {
        let result = process_kit(pool, fetcher, repo_root, &kit, single_kit).await;
        if single_kit {
            result?;
        } else if let Err(e) = result {
            eprintln!("pages failed for kit {}: {e:#}", kit.id);
        }
    }
    Ok(())
}

async fn process_kit(
    pool: &PgPool,
    fetcher: &Fetcher,
    repo_root: &Path,
    kit: &Kit,
    strict: bool,
) -> anyhow::Result<()> {
    let pdf_url = match &kit.pdf_url {
        Some(url) => url.clone(),
        None => {
            if strict {
                bail!("no manual for kit {}", kit.id);
            }
            println!("no manual");
            return Ok(());
        }
    };

    let pdf_rel = format!("data/pdfs/{}.pdf", kit.id);
    let pdf_path = repo_root.join(&pdf_rel);

    if !ensure_pdf(fetcher, &pdf_url, &pdf_path).await? {
        if strict {
            bail!("pdf missing for kit {}", kit.id);
        }
        let mut cleared = kit.clone();
        cleared.pdf_url = None;
        upsert_kit(pool, &cleared).await?;
        println!("pdf missing for kit {}", kit.id);
        return Ok(());
    }

    let pages_rel_dir = format!("data/pages/{}", kit.id);
    let pages_dir = repo_root.join(&pages_rel_dir);
    fs_create_dir_all(&pages_dir)?;

    let rendered =
        try_render_with_redownload(fetcher, &pdf_url, &pdf_path, &pages_dir).await?;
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