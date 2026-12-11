use crate::parse::parse_grade_full;
use sqlx::PgPool;
use unicode_normalization::UnicodeNormalization;

fn nfkc(s: &str) -> String {
    s.chars().nfkc().collect()
}

pub fn grade_from_name_en(name_en: &str) -> Option<String> {
    let name = nfkc(name_en);
    let upper = name.to_ascii_uppercase();

    if upper.starts_with("ENTRY GRADE") {
        return Some("EG".to_string());
    }
    if upper.starts_with("FULL MECHANICS") {
        return Some("FM".to_string());
    }
    if upper.starts_with("BB SENSHI") {
        return Some("SD".to_string());
    }
    if upper.starts_with("BB ") {
        return Some("SD".to_string());
    }
    if upper == "HI-RESOLUTION MODEL" || upper.starts_with("HI-RESOLUTION MODEL ") {
        return Some("HiRM".to_string());
    }
    if upper.split_whitespace().next() == Some("SDBF") {
        return Some("SD".to_string());
    }

    let first = name.split_whitespace().next()?;
    let word = first.to_ascii_uppercase();

    if word == "RE/100" {
        return Some("RE/100".to_string());
    }
    if word == "MGSD" {
        return Some("MGSD".to_string());
    }
    if word == "MGEX" {
        return Some("MGEX".to_string());
    }
    if word.starts_with("HG") {
        return Some("HG".to_string());
    }
    if word == "RG" {
        return Some("RG".to_string());
    }
    if word == "MG" {
        return Some("MG".to_string());
    }
    if word == "PG" {
        return Some("PG".to_string());
    }
    if word == "SD" {
        return Some("SD".to_string());
    }
    None
}

pub async fn backfill_null_grades(pool: &PgPool) -> anyhow::Result<()> {
    let rows: Vec<(i64, String, String, Option<String>)> = sqlx::query_as(
        "SELECT id, brand, name, name_en FROM kits WHERE grade IS NULL ORDER BY id",
    )
    .fetch_all(pool)
    .await?;

    let m = rows.len();
    let mut n = 0usize;
    for (id, brand, name, name_en) in rows {
        let Some(grade) = parse_grade_full(&brand, &name, name_en.as_deref()) else {
            continue;
        };
        let result = sqlx::query("UPDATE kits SET grade = $2 WHERE id = $1 AND grade IS NULL")
            .bind(id)
            .bind(&grade)
            .execute(pool)
            .await?;
        n += result.rows_affected() as usize;
    }
    println!("backfilled {n} of {m}");
    Ok(())
}