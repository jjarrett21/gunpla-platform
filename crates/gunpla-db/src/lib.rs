use anyhow::Context;
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgPool, Postgres, QueryBuilder};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Kit {
    pub id: i64,
    pub name: String,
    pub name_en: Option<String>,
    pub product_code: String,
    pub brand: String,
    pub series: String,
    pub grade: Option<String>,
    pub is_gunpla: bool,
    pub release_date: Option<String>,
    pub image_url: String,
    pub pdf_url: Option<String>,
    pub page_count: Option<i64>,
    pub crawled_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Page {
    pub kit_id: i64,
    pub page_no: i64,
    pub width_px: i64,
    pub height_px: i64,
    pub image_path: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Step {
    pub kit_id: i64,
    pub step_no: i64,
    pub page_no: i64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub confidence: f64,
    pub model: String,
}

#[derive(Debug, Clone)]
pub struct KitQuery {
    pub q: Option<String>,
    pub grade: Option<String>,
    pub gunpla_only: bool,
    pub page: i64,
    pub per_page: i64,
}

pub async fn connect(url: &str) -> anyhow::Result<PgPool> {
    let pool = PgPool::connect(url).await?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("run migrations")?;
    Ok(pool)
}

pub async fn upsert_kit(pool: &PgPool, kit: &Kit) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        INSERT INTO kits (
            id, name, name_en, product_code, brand, series, grade, is_gunpla,
            release_date, image_url, pdf_url, page_count, crawled_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
        ON CONFLICT (id) DO UPDATE SET
            name = EXCLUDED.name,
            name_en = COALESCE(EXCLUDED.name_en, kits.name_en),
            product_code = EXCLUDED.product_code,
            brand = EXCLUDED.brand,
            series = EXCLUDED.series,
            grade = EXCLUDED.grade,
            is_gunpla = EXCLUDED.is_gunpla,
            release_date = EXCLUDED.release_date,
            image_url = EXCLUDED.image_url,
            pdf_url = EXCLUDED.pdf_url,
            page_count = CASE WHEN kits.pdf_url IS NOT DISTINCT FROM EXCLUDED.pdf_url
                THEN COALESCE(EXCLUDED.page_count, kits.page_count) ELSE EXCLUDED.page_count END,
            crawled_at = EXCLUDED.crawled_at
        "#,
    )
    .bind(kit.id)
    .bind(&kit.name)
    .bind(&kit.name_en)
    .bind(&kit.product_code)
    .bind(&kit.brand)
    .bind(&kit.series)
    .bind(&kit.grade)
    .bind(kit.is_gunpla)
    .bind(&kit.release_date)
    .bind(&kit.image_url)
    .bind(&kit.pdf_url)
    .bind(kit.page_count)
    .bind(kit.crawled_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn kit_exists(pool: &PgPool, id: i64) -> anyhow::Result<bool> {
    let row: Option<(i32,)> = sqlx::query_as("SELECT 1 FROM kits WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(row.is_some())
}

pub async fn get_kit(pool: &PgPool, id: i64) -> anyhow::Result<Option<Kit>> {
    let kit = sqlx::query_as::<_, Kit>("SELECT * FROM kits WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(kit)
}

fn append_kit_filters<'a>(builder: &mut QueryBuilder<'a, Postgres>, q: &'a KitQuery) {
    let mut needs_where = true;
    let mut push_where = |b: &mut QueryBuilder<'a, Postgres>| {
        if needs_where {
            b.push(" WHERE ");
            needs_where = false;
        } else {
            b.push(" AND ");
        }
    };

    if q.gunpla_only {
        push_where(builder);
        builder.push("is_gunpla = true");
    }
    if let Some(grade) = &q.grade {
        push_where(builder);
        builder.push("grade = ");
        builder.push_bind(grade);
    }
    if let Some(term) = &q.q {
        let term: String = term.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        if !term.is_empty() {
            push_where(builder);
            builder.push("(");
            builder.push("name ILIKE '%' || ");
            builder.push_bind(term.clone());
            builder.push(" || '%' OR name_en ILIKE '%' || ");
            builder.push_bind(term.clone());
            builder.push(" || '%' OR product_code ILIKE '%' || ");
            builder.push_bind(term.clone());
            builder.push(" || '%')");
        }
    }
}

pub async fn list_kits(pool: &PgPool, q: &KitQuery) -> anyhow::Result<(Vec<Kit>, i64)> {
    let mut count_builder = QueryBuilder::new("SELECT COUNT(*)::bigint FROM kits");
    append_kit_filters(&mut count_builder, q);
    let total: i64 = count_builder.build_query_scalar().fetch_one(pool).await?;

    let per_page = q.per_page.clamp(1, 100);
    let offset = (q.page.max(1) - 1).saturating_mul(per_page);
    let mut list_builder = QueryBuilder::new("SELECT * FROM kits");
    append_kit_filters(&mut list_builder, q);
    list_builder.push(" ORDER BY release_date DESC NULLS LAST, id DESC LIMIT ");
    list_builder.push_bind(per_page);
    list_builder.push(" OFFSET ");
    list_builder.push_bind(offset);

    let kits = list_builder.build_query_as::<Kit>().fetch_all(pool).await?;
    Ok((kits, total))
}

pub async fn kits_needing_pages(pool: &PgPool, limit: i64) -> anyhow::Result<Vec<Kit>> {
    let kits = sqlx::query_as::<_, Kit>(
        r#"
        SELECT * FROM kits
        WHERE pdf_url IS NOT NULL
          AND page_count IS NULL
          AND is_gunpla = true
        ORDER BY id
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(kits)
}

pub async fn kits_missing_name_en(pool: &PgPool, limit: i64) -> anyhow::Result<Vec<(i64, String)>> {
    let rows = sqlx::query_as::<_, (i64, String)>(
        r#"
        SELECT id, name FROM kits
        WHERE name_en IS NULL
        ORDER BY id
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn set_name_en(pool: &PgPool, id: i64, name_en: &str) -> anyhow::Result<()> {
    sqlx::query("UPDATE kits SET name_en = $2 WHERE id = $1")
        .bind(id)
        .bind(name_en)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn replace_pages(pool: &PgPool, kit_id: i64, pages: &[Page]) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT 1 FROM kits WHERE id = $1 FOR UPDATE")
        .bind(kit_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM pages WHERE kit_id = $1")
        .bind(kit_id)
        .execute(&mut *tx)
        .await?;

    for page in pages {
        sqlx::query(
            r#"
            INSERT INTO pages (kit_id, page_no, width_px, height_px, image_path)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(kit_id)
        .bind(page.page_no)
        .bind(page.width_px)
        .bind(page.height_px)
        .bind(&page.image_path)
        .execute(&mut *tx)
        .await?;
    }

    let count = pages.len() as i64;
    sqlx::query("UPDATE kits SET page_count = $2 WHERE id = $1")
        .bind(kit_id)
        .bind(count)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(())
}

pub async fn pages_for_kit(pool: &PgPool, kit_id: i64) -> anyhow::Result<Vec<Page>> {
    let pages = sqlx::query_as::<_, Page>(
        "SELECT * FROM pages WHERE kit_id = $1 ORDER BY page_no",
    )
    .bind(kit_id)
    .fetch_all(pool)
    .await?;
    Ok(pages)
}

pub async fn replace_steps(pool: &PgPool, kit_id: i64, steps: &[Step]) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT 1 FROM kits WHERE id = $1 FOR UPDATE")
        .bind(kit_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM steps WHERE kit_id = $1")
        .bind(kit_id)
        .execute(&mut *tx)
        .await?;

    for step in steps {
        sqlx::query(
            r#"
            INSERT INTO steps (kit_id, page_no, step_no, x, y, w, h, confidence, model)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
        )
        .bind(kit_id)
        .bind(step.page_no)
        .bind(step.step_no)
        .bind(step.x)
        .bind(step.y)
        .bind(step.w)
        .bind(step.h)
        .bind(step.confidence)
        .bind(&step.model)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(())
}

pub async fn list_steps(pool: &PgPool, kit_id: i64) -> anyhow::Result<Vec<Step>> {
    let steps = sqlx::query_as::<_, Step>(
        "SELECT * FROM steps WHERE kit_id = $1 ORDER BY page_no, step_no",
    )
    .bind(kit_id)
    .fetch_all(pool)
    .await?;
    Ok(steps)
}