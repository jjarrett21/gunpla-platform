use anyhow::{Context, bail};
use gunpla_db::{kits_missing_name_en, set_name_en};
use serde::Deserialize;
use sqlx::PgPool;
use std::collections::HashSet;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct NamesOpts {
    pub batch: usize,
    pub limit: Option<i64>,
}

pub fn build_prompt(items: &[(i64, String)]) -> String {
    let kits_json = serde_json::to_string(items).expect("serialize kit names");
    format!(
        r#"You are given Bandai Hobby manual catalog kits as [id, japanese_name] pairs:
{kits_json}

Return ONLY a JSON array with one object per kit you can name, each shaped {{"id": <number>, "name_en": "<string>"}}.
Use the official Bandai English product name. Keep grade and scale in the English name when they appear in the Japanese name (e.g. "MG 1/100 Blaze Zaku Phantom (Heine Westenfluss Custom)").
Do not include markdown fences or any other text — only the JSON array."#
    )
}

#[derive(Deserialize)]
struct NameEntry {
    id: i64,
    name_en: String,
}

fn json_payload(text: &str) -> &str {
    let text = text.trim();
    if !text.starts_with("```") {
        return text;
    }
    let mut rest = text.strip_prefix("```").unwrap_or(text).trim_start();
    if let Some(stripped) = rest.strip_prefix("json") {
        rest = stripped.trim_start();
    }
    if let Some(end) = rest.rfind("```") {
        return rest[..end].trim();
    }
    rest
}

pub fn parse_names(json: &str, allowed_ids: &HashSet<i64>) -> anyhow::Result<Vec<(i64, String)>> {
    let payload = json_payload(json);
    let entries: Vec<NameEntry> =
        serde_json::from_str(payload).context("parse name_en JSON array")?;
    let mut out = Vec::new();
    for entry in entries {
        if !allowed_ids.contains(&entry.id) {
            continue;
        }
        let name_en = entry.name_en.trim();
        if name_en.is_empty() {
            continue;
        }
        out.push((entry.id, name_en.to_string()));
    }
    Ok(out)
}

fn invoke_claude(prompt: &str) -> anyhow::Result<String> {
    let output = Command::new("claude")
        .args(["-p", "--output-format", "json", prompt])
        .output()
        .context("run claude -p (is Claude Code installed?)")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("claude -p failed: {stderr}");
    }
    let stdout = String::from_utf8(output.stdout).context("claude stdout utf-8")?;
    let envelope: serde_json::Value =
        serde_json::from_str(stdout.trim()).context("parse claude JSON envelope")?;
    let result = envelope
        .get("result")
        .and_then(|v| v.as_str())
        .context("claude response missing result field")?;
    Ok(result.to_string())
}

pub async fn run(pool: &PgPool, opts: NamesOpts) -> anyhow::Result<()> {
    let batch_size = opts.batch.max(1);
    let max_kits = opts.limit.unwrap_or(i64::MAX);
    let mut processed = 0i64;

    while processed < max_kits {
        let chunk_limit = (max_kits - processed).min(batch_size as i64);
        let items = kits_missing_name_en(pool, chunk_limit).await?;
        if items.is_empty() {
            break;
        }

        let allowed: HashSet<i64> = items.iter().map(|(id, _)| *id).collect();
        let prompt = build_prompt(&items);
        let response_text = invoke_claude(&prompt)?;
        let parsed = parse_names(&response_text, &allowed)?;

        for (id, name_en) in parsed {
            set_name_en(pool, id, &name_en).await?;
            eprintln!("{id}\t{name_en}");
        }

        processed += items.len() as i64;
    }

    Ok(())
}