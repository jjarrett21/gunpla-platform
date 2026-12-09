use anyhow::{bail, Context};
use gunpla_db::{get_kit, pages_for_kit, replace_steps, Kit, Step};
use serde::Deserialize;
use sqlx::PgPool;
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, clap::ValueEnum, Default)]
pub enum Detector {
    #[default]
    Cv,
    Claude,
}

pub struct StepsOpts {
    pub kit_id: Option<i64>,
    pub limit: Option<i64>,
    pub detector: Detector,
}

#[derive(Debug, Deserialize)]
struct RawStep {
    step_no: i64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    confidence: f64,
}

fn coord_ok(v: f64) -> bool {
    (0.0..=1.0).contains(&v)
}

pub fn parse_detector_output(
    json: &str,
    kit_id: i64,
    page_no: i64,
    model: &str,
) -> anyhow::Result<Vec<Step>> {
    let raw: Vec<RawStep> = serde_json::from_str(json).context("parse detector JSON")?;
    let mut best: HashMap<i64, RawStep> = HashMap::new();
    for item in raw {
        if !coord_ok(item.x) || !coord_ok(item.y) || !coord_ok(item.w) || !coord_ok(item.h) {
            bail!("coordinates must be in [0, 1]");
        }
        match best.entry(item.step_no) {
            Entry::Occupied(mut slot) => {
                if item.confidence > slot.get().confidence {
                    *slot.get_mut() = item;
                }
            }
            Entry::Vacant(slot) => {
                slot.insert(item);
            }
        }
    }
    let mut steps: Vec<Step> = best
        .into_values()
        .map(|r| Step {
            kit_id,
            seq: 0,
            part: 0,
            step_no: r.step_no,
            page_no,
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            confidence: r.confidence,
            model: model.to_string(),
        })
        .collect();
    steps.sort_by_key(|s| s.step_no);
    Ok(steps)
}

pub fn detector_script(repo_root: &Path) -> PathBuf {
    repo_root.join("tools/steps/detect_steps.py")
}

/// Runs the detector once for all `image_paths` and returns one JSON array per page, in order.
pub fn run_cv_detector(repo_root: &Path, image_paths: &[PathBuf]) -> anyhow::Result<Vec<String>> {
    let script = detector_script(repo_root);
    let mut args = vec![
        "run".to_string(),
        script.to_str().context("detector script path")?.to_string(),
    ];
    for path in image_paths {
        args.push(path.to_str().context("page image path")?.to_string());
    }
    let output = Command::new("uv")
        .args(&args)
        .current_dir(repo_root)
        .output()
        .context("run cv detector")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("detect_steps.py failed: {stderr}");
    }
    let stdout = String::from_utf8(output.stdout).context("detector stdout utf-8")?;
    let lines: Vec<String> = stdout.lines().map(str::to_string).collect();
    if lines.len() != image_paths.len() {
        bail!("detector printed {} results for {} pages", lines.len(), image_paths.len());
    }
    Ok(lines)
}

fn extract_json_array(text: &str) -> anyhow::Result<&str> {
    if let Some(start) = text.find('[') {
        if let Some(end) = text.rfind(']') {
            if end >= start {
                return Ok(&text[start..=end]);
            }
        }
    }
    bail!("no JSON array in detector output")
}

pub fn run_claude_detector(image_path: &Path) -> anyhow::Result<String> {
    let path_str = image_path.to_str().context("page image path")?;
    let prompt = format!(
        "Look at the manual page image at {path_str}. Return only a JSON array of assembly \
         step panels, each object with keys step_no (int), x, y, w, h, confidence (floats \
         normalized 0-1 to the image). No markdown."
    );
    let output = Command::new("claude")
        // Read must be allowed or the CLI cannot open the page image; measured 22% panel recall vs ~70% for cv on held-out kit 2678
        .args(["-p", &prompt, "--output-format", "json", "--allowedTools", "Read"])
        .output()
        .context("run claude detector")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("claude -p failed: {stderr}");
    }
    let stdout = String::from_utf8(output.stdout).context("claude stdout utf-8")?;
    let outer: serde_json::Value = serde_json::from_str(&stdout).context("parse claude envelope")?;
    let text = outer
        .get("result")
        .and_then(|v| v.as_str())
        .unwrap_or(&stdout);
    let json = extract_json_array(text)?;
    Ok(json.to_string())
}

async fn kits_with_pages(pool: &PgPool, limit: i64) -> anyhow::Result<Vec<Kit>> {
    let kits = sqlx::query_as::<_, Kit>(
        r#"
        SELECT * FROM kits
        WHERE is_gunpla = true AND page_count IS NOT NULL
        ORDER BY id
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(kits)
}

pub async fn run(pool: &PgPool, opts: StepsOpts, repo_root: &Path) -> anyhow::Result<()> {
    let kits = if let Some(id) = opts.kit_id {
        let Some(kit) = get_kit(pool, id).await? else {
            bail!("kit {id} not found");
        };
        vec![kit]
    } else {
        let limit = opts.limit.unwrap_or(10);
        kits_with_pages(pool, limit).await?
    };

    let model = match opts.detector {
        Detector::Cv => "cv",
        Detector::Claude => "claude-cli",
    };

    for kit in kits {
        process_kit(pool, repo_root, &kit, opts.detector, model).await?;
    }
    Ok(())
}

async fn process_kit(
    pool: &PgPool,
    repo_root: &Path,
    kit: &Kit,
    detector: Detector,
    model: &str,
) -> anyhow::Result<()> {
    let pages = pages_for_kit(pool, kit.id).await?;
    if pages.is_empty() {
        println!("no pages for kit {}", kit.id);
        return Ok(());
    }

    let mut image_paths = Vec::new();
    for page in &pages {
        let image_path = repo_root.join(&page.image_path);
        if !image_path.is_file() {
            bail!("missing page image {}", image_path.display());
        }
        image_paths.push(image_path);
    }
    let mut all_steps = Vec::new();
    let mut add_page = |page_no: i64, json: &str| -> anyhow::Result<()> {
        let mut steps = parse_detector_output(json.trim(), kit.id, page_no, model)
            .with_context(|| format!("kit {} page {page_no}", kit.id))?;
        all_steps.append(&mut steps);
        Ok(())
    };
    match detector {
        Detector::Cv => {
            let outputs = run_cv_detector(repo_root, &image_paths)?;
            for (page, json) in pages.iter().zip(&outputs) {
                add_page(page.page_no, json)?;
            }
        }
        // Parse each Claude answer before asking about the next page.
        Detector::Claude => {
            for (page, path) in pages.iter().zip(&image_paths) {
                add_page(page.page_no, &run_claude_detector(path)?)?;
            }
        }
    }

    for (seq, step) in all_steps.iter_mut().enumerate() {
        step.seq = seq as i32;
        step.part = 0;
    }

    replace_steps(pool, kit.id, &all_steps).await?;
    println!(
        "stored {} steps for kit {}",
        all_steps.len(),
        kit.id
    );
    Ok(())
}