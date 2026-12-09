use anyhow::{bail, Context};
use gunpla_db::{get_kit, pages_for_kit, replace_steps, Kit, Step};
use serde::Deserialize;
use sqlx::PgPool;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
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

#[derive(Debug, Clone, Deserialize)]
pub struct RawStep {
    pub step_no: i64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub confidence: f64,
    #[serde(default = "default_printed")]
    pub printed: bool,
    #[serde(default)]
    pub source: String,
}

fn default_printed() -> bool {
    true
}

fn coord_ok(v: f64) -> bool {
    (0.0..=1.0).contains(&v)
}

fn model_from_source(source: &str) -> &'static str {
    if source == "yolo" {
        "yolo11s"
    } else {
        "cv"
    }
}

pub fn parse_detector_output(json: &str) -> anyhow::Result<Vec<RawStep>> {
    let raw: Vec<RawStep> = serde_json::from_str(json).context("parse detector JSON")?;
    for item in &raw {
        if !coord_ok(item.x) || !coord_ok(item.y) || !coord_ok(item.w) || !coord_ok(item.h) {
            bail!("coordinates must be in [0, 1]");
        }
    }
    Ok(raw)
}

/// Keeps the higher-confidence box when `step_no` repeats on one Claude page.
pub fn dedupe_claude_page(raw: Vec<RawStep>) -> Vec<RawStep> {
    let mut best: HashMap<i64, RawStep> = HashMap::new();
    for item in raw {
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
    let mut steps: Vec<RawStep> = best.into_values().collect();
    steps.sort_by_key(|r| r.step_no);
    steps
}

pub fn sequence_pages(kit_id: i64, pages: &[(i64, Vec<RawStep>)]) -> Vec<Step> {
    let mut out = Vec::new();
    let mut seq_counter = 0i32;

    let mut sorted_pages: Vec<(i64, Vec<RawStep>)> = pages.to_vec();
    sorted_pages.sort_by_key(|(page_no, _)| *page_no);

    for (page_no, boxes) in &mut sorted_pages {
        let mut seen = HashSet::new();
        boxes.retain(|b| {
            seen.insert((
                b.step_no,
                b.printed,
                [b.x, b.y, b.w, b.h].map(f64::to_bits),
            ))
        });
        let printed_count = boxes.iter().filter(|b| b.printed).count();
        let merge_unprinted = !boxes.is_empty() && printed_count * 2 >= boxes.len();

        let mut step_parts: HashMap<i64, (i32, i16)> = HashMap::new();
        let mut last_printed_step_no: Option<i64> = None;

        for raw in boxes {
            let model = model_from_source(&raw.source).to_string();
            let make_step = |seq: i32, part: i16, step_no: i64| Step {
                kit_id,
                seq,
                part,
                step_no,
                page_no: *page_no,
                x: raw.x,
                y: raw.y,
                w: raw.w,
                h: raw.h,
                confidence: raw.confidence,
                model: model.clone(),
            };

            if raw.printed {
                if let Some((seq, part)) = step_parts.get(&raw.step_no).copied() {
                    out.push(make_step(seq, part, raw.step_no));
                    step_parts.insert(raw.step_no, (seq, part + 1));
                } else {
                    let seq = seq_counter;
                    seq_counter += 1;
                    out.push(make_step(seq, 0, raw.step_no));
                    step_parts.insert(raw.step_no, (seq, 1));
                }
                last_printed_step_no = Some(raw.step_no);
            } else if merge_unprinted {
                if let Some(step_no) = last_printed_step_no {
                    let (seq, part) = step_parts
                        .get(&step_no)
                        .copied()
                        .expect("printed step precedes unprinted merge");
                    out.push(make_step(seq, part, step_no));
                    step_parts.insert(step_no, (seq, part + 1));
                } else {
                    let seq = seq_counter;
                    seq_counter += 1;
                    out.push(make_step(seq, 0, raw.step_no));
                }
            } else {
                let seq = seq_counter;
                seq_counter += 1;
                out.push(make_step(seq, 0, raw.step_no));
            }
        }
    }

    out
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
    let single_kit = opts.kit_id.is_some();
    let kits = if let Some(id) = opts.kit_id {
        let Some(kit) = get_kit(pool, id).await? else {
            bail!("kit {id} not found");
        };
        vec![kit]
    } else {
        let limit = opts.limit.unwrap_or(10);
        kits_with_pages(pool, limit).await?
    };

    let mut failures = 0usize;
    for kit in kits {
        let result = process_kit(pool, repo_root, &kit, opts.detector, single_kit).await;
        if single_kit {
            result?;
        } else if let Err(e) = result {
            eprintln!("steps failed for kit {}: {e:#}", kit.id);
            failures += 1;
        }
    }
    if failures > 0 {
        bail!("steps failed for {failures} kit(s)");
    }
    Ok(())
}

async fn process_kit(
    pool: &PgPool,
    repo_root: &Path,
    kit: &Kit,
    detector: Detector,
    strict: bool,
) -> anyhow::Result<()> {
    let pages = pages_for_kit(pool, kit.id).await?;
    if pages.is_empty() {
        if strict {
            bail!("no pages for kit {}", kit.id);
        }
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
    let mut page_steps: Vec<(i64, Vec<RawStep>)> = Vec::new();
    match detector {
        Detector::Cv => {
            let outputs = run_cv_detector(repo_root, &image_paths)?;
            for (page, json) in pages.iter().zip(&outputs) {
                let raw = parse_detector_output(json.trim())
                    .with_context(|| format!("kit {} page {}", kit.id, page.page_no))?;
                page_steps.push((page.page_no, raw));
            }
        }
        Detector::Claude => {
            for (page, path) in pages.iter().zip(&image_paths) {
                let raw = parse_detector_output(&run_claude_detector(path)?)
                    .with_context(|| format!("kit {} page {}", kit.id, page.page_no))?;
                page_steps.push((page.page_no, dedupe_claude_page(raw)));
            }
        }
    }

    let mut all_steps = sequence_pages(kit.id, &page_steps);
    if matches!(detector, Detector::Claude) {
        for step in &mut all_steps {
            step.model = "claude-cli".to_string();
        }
    }

    replace_steps(pool, kit.id, &all_steps).await?;
    println!(
        "stored {} steps for kit {}",
        all_steps.len(),
        kit.id
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(
        step_no: i64,
        printed: bool,
        source: &str,
    ) -> RawStep {
        raw_conf(step_no, printed, source, 0.9)
    }

    fn raw_conf(step_no: i64, printed: bool, source: &str, confidence: f64) -> RawStep {
        RawStep {
            step_no,
            x: 0.1,
            y: 0.1,
            w: 0.2,
            h: 0.2,
            confidence,
            printed,
            source: source.to_string(),
        }
    }

    #[test]
    fn unprinted_joins_previous_printed() {
        let pages = [(
            1_i64,
            vec![
                raw(3, true, "cv"),
                raw(99, false, "cv"),
                raw(4, true, "cv"),
            ],
        )];
        let steps = sequence_pages(42, &pages);
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[0].seq, 0);
        assert_eq!(steps[0].part, 0);
        assert_eq!(steps[0].step_no, 3);
        assert_eq!(steps[1].seq, 0);
        assert_eq!(steps[1].part, 1);
        assert_eq!(steps[1].step_no, 3);
        assert_eq!(steps[2].seq, 1);
        assert_eq!(steps[2].part, 0);
        assert_eq!(steps[2].step_no, 4);
    }

    #[test]
    fn unprinted_first_box_is_own_step() {
        let pages = [(1_i64, vec![raw(99, false, "cv"), raw(3, true, "cv")])];
        let steps = sequence_pages(1, &pages);
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].seq, 0);
        assert_eq!(steps[0].part, 0);
        assert_eq!(steps[1].seq, 1);
        assert_eq!(steps[1].part, 0);
    }

    #[test]
    fn mostly_unprinted_page_no_merge() {
        let pages = [(
            1_i64,
            vec![raw(1, true, "cv"), raw(2, false, "cv"), raw(3, false, "cv")],
        )];
        let steps = sequence_pages(1, &pages);
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[0].seq, 0);
        assert_eq!(steps[1].seq, 1);
        assert_eq!(steps[2].seq, 2);
        assert!(steps.iter().all(|s| s.part == 0));
    }

    #[test]
    fn seq_continues_across_pages() {
        let pages = [
            (2_i64, vec![raw(2, true, "cv")]),
            (1_i64, vec![raw(1, true, "cv")]),
        ];
        let steps = sequence_pages(1, &pages);
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].page_no, 1);
        assert_eq!(steps[0].seq, 0);
        assert_eq!(steps[1].page_no, 2);
        assert_eq!(steps[1].seq, 1);
    }

    #[test]
    fn exact_duplicates_do_not_count_toward_wrapping() {
        let printed = raw(3, true, "cv");
        let pages = [(
            1,
            vec![
                printed.clone(),
                raw(10, false, "cv"),
                printed,
                raw(11, false, "cv"),
            ],
        )];
        let steps = sequence_pages(1, &pages);
        let positions: Vec<_> = steps.iter().map(|s| (s.seq, s.part, s.step_no)).collect();
        assert_eq!(positions, [(0, 0, 3), (1, 0, 10), (2, 0, 11)]);
    }

    #[test]
    fn duplicate_printed_on_mostly_unprinted_page() {
        let distinct_box = RawStep {
            x: 0.5,
            ..raw(3, true, "cv")
        };
        let pages = [(
            1_i64,
            vec![
                raw(3, true, "cv"),
                distinct_box,
                raw(10, false, "cv"),
                raw(11, false, "cv"),
                raw(12, false, "cv"),
            ],
        )];
        let steps = sequence_pages(1, &pages);
        assert_eq!(steps.len(), 5);
        assert_eq!(steps[0].seq, 0);
        assert_eq!(steps[0].part, 0);
        assert_eq!(steps[1].seq, 0);
        assert_eq!(steps[1].part, 1);
        assert_eq!(steps[2].part, 0);
        assert_eq!(steps[3].part, 0);
        assert_eq!(steps[4].part, 0);
        assert_eq!(steps[2].seq, 1);
        assert_eq!(steps[3].seq, 2);
        assert_eq!(steps[4].seq, 3);
    }

    #[test]
    fn claude_dedupe_keeps_higher_confidence_one_step_per_label() {
        let page = vec![
            raw_conf(7, true, "", 0.4),
            raw_conf(7, true, "", 0.9),
            raw_conf(8, true, "", 0.8),
        ];
        let deduped = dedupe_claude_page(page);
        let steps = sequence_pages(1, &[(1, deduped)]);
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].step_no, 7);
        assert_eq!(steps[0].part, 0);
        assert!((steps[0].confidence - 0.9).abs() < f64::EPSILON);
        assert_eq!(steps[1].step_no, 8);
        assert_eq!(steps[1].part, 0);
    }

    #[test]
    fn model_name_from_source() {
        let pages = [(1_i64, vec![raw(1, true, "yolo")])];
        let steps = sequence_pages(1, &pages);
        assert_eq!(steps[0].model, "yolo11s");
    }
}