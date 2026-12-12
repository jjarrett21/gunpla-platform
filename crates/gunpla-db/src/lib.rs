mod search;

use anyhow::Context;
use chrono::{DateTime, Utc};
use search::escape_like;
pub use search::{parse_query, ParsedQuery};
use serde::ser::SerializeStruct;
use serde::Serialize;
use sqlx::{PgPool, Postgres, QueryBuilder};
use std::collections::HashSet;

#[derive(Debug, Clone, sqlx::FromRow)]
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
    pub manual_ready_at: Option<DateTime<Utc>>,
    #[sqlx(default)]
    pub step_count: i64,
    #[sqlx(skip)]
    pub has_manual: bool,
}

impl Serialize for Kit {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut st = serializer.serialize_struct("Kit", 15)?;
        st.serialize_field("id", &self.id)?;
        st.serialize_field("name", &self.name)?;
        st.serialize_field("name_en", &self.name_en)?;
        st.serialize_field("product_code", &self.product_code)?;
        st.serialize_field("brand", &self.brand)?;
        st.serialize_field("series", &self.series)?;
        st.serialize_field("grade", &self.grade)?;
        st.serialize_field("is_gunpla", &self.is_gunpla)?;
        st.serialize_field("release_date", &self.release_date)?;
        st.serialize_field("image_url", &self.image_url)?;
        st.serialize_field("pdf_url", &self.pdf_url)?;
        st.serialize_field("page_count", &self.page_count)?;
        st.serialize_field("crawled_at", &self.crawled_at)?;
        st.serialize_field("step_count", &self.step_count)?;
        st.serialize_field("has_manual", &self.manual_ready_at.is_some())?;
        st.end()
    }
}

fn kit_with_flags(mut kit: Kit) -> Kit {
    kit.has_manual = kit.manual_ready_at.is_some();
    kit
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
    pub seq: i32,
    pub part: i16,
    pub step_no: i64,
    pub page_no: i64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub confidence: f64,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct StepImage {
    pub kit_id: i64,
    pub seq: i32,
    pub width_px: i32,
    pub height_px: i32,
    pub object_key: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct PageImage {
    pub kit_id: i64,
    pub page_no: i64,
    pub width_px: i32,
    pub height_px: i32,
    pub object_key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KitSort {
    Relevance,
    Newest,
}

#[derive(Debug, Clone)]
pub struct KitQuery {
    pub q: Option<String>,
    pub grade: Option<String>,
    pub gunpla_only: bool,
    pub manual_only: bool,
    pub sort: Option<KitSort>,
    pub ids: Option<Vec<i64>>,
    pub page: i64,
    pub per_page: i64,
}

#[derive(Debug, Clone)]
pub struct KitPage {
    pub items: Vec<Kit>,
    pub total: i64,
    pub fuzzy: bool,
}

const TITLE_PREFIX_STRIPPED: &str =
    "regexp_replace(regexp_replace(gunpla_norm(COALESCE(kits.name_en, '')), '^(hg|rg|mg|pg|eg|sd|mgsd|mgex|fm|re 100|hirm) ', ''), '^(1 )?[0-9]+ [0-9]+ ', '')";

const STEP_COUNT_SQL: &str =
    // Viewer steps are grouped by seq (one seq can have several part rows).
    "(SELECT count(DISTINCT s.seq)::bigint FROM steps s WHERE s.kit_id = kits.id) AS step_count";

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
    let sql = format!("SELECT kits.*, {STEP_COUNT_SQL} FROM kits WHERE id = $1");
    let kit = sqlx::query_as::<_, Kit>(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await?
        .map(kit_with_flags);
    Ok(kit)
}

struct KitSearchPlan {
    parsed: ParsedQuery,
    sort: KitSort,
    raw_query: Option<String>,
    norm_tokens: Vec<String>,
    /// Typed as one character (e.g. "ν", which normalises to "nu"): match at a word start only.
    word_start_only: Vec<bool>,
    like_binds: Vec<String>,
    has_tokens: bool,
}

async fn normalized_search_tokens(
    pool: &PgPool,
    tokens: &[String],
) -> anyhow::Result<Vec<(String, String)>> {
    if tokens.is_empty() {
        return Ok(vec![]);
    }
    let rows: Vec<(String, String)> = sqlx::query_as(
        r#"
        SELECT n, tok
        FROM unnest($1::text[]) WITH ORDINALITY AS t(tok, i),
        LATERAL (SELECT public.gunpla_norm(tok) AS n) x
        WHERE n <> ''
        ORDER BY i
        "#,
    )
    .bind(tokens)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

async fn build_kit_search_plan(pool: &PgPool, q: &KitQuery) -> anyhow::Result<KitSearchPlan> {
    let parsed = q
        .q
        .as_deref()
        .map(search::parse_query)
        .unwrap_or_else(|| ParsedQuery {
            grade: None,
            tokens: vec![],
        });

    let (norm_tokens, word_start_only): (Vec<String>, Vec<bool>) =
        normalized_search_tokens(pool, &parsed.tokens)
            .await?
            .into_iter()
            .map(|(n, raw)| (n, raw.chars().count() == 1))
            .unzip();
    let has_tokens = !norm_tokens.is_empty();
    let sort = match q.sort {
        Some(KitSort::Relevance) if !has_tokens => KitSort::Newest,
        Some(s) => s,
        None if !has_tokens => KitSort::Newest,
        None => KitSort::Relevance,
    };

    let like_binds: Vec<String> = norm_tokens.iter().map(|t| escape_like(t)).collect();
    let raw_query = q.q.as_ref().filter(|s| !s.is_empty()).cloned();

    Ok(KitSearchPlan {
        parsed,
        sort,
        raw_query,
        like_binds,
        norm_tokens,
        word_start_only,
        has_tokens,
    })
}

fn push_sql_where<'a>(needs_where: &mut bool, builder: &mut QueryBuilder<'a, Postgres>) {
    if *needs_where {
        builder.push(" WHERE ");
        *needs_where = false;
    } else {
        builder.push(" AND ");
    }
}

fn append_base_filters<'a>(
    builder: &mut QueryBuilder<'a, Postgres>,
    needs_where: &mut bool,
    q: &'a KitQuery,
    plan: &'a KitSearchPlan,
) {
    if q.gunpla_only {
        push_sql_where(needs_where, builder);
        builder.push("kits.is_gunpla = true");
    }
    if let Some(grade) = &q.grade {
        push_sql_where(needs_where, builder);
        builder.push("kits.grade = ");
        builder.push_bind(grade);
    }
    if let Some(grade) = &plan.parsed.grade {
        push_sql_where(needs_where, builder);
        builder.push("kits.grade = ");
        builder.push_bind(grade);
    }
    if q.manual_only {
        push_sql_where(needs_where, builder);
        builder.push("kits.manual_ready_at IS NOT NULL");
    }
    if let Some(ids) = &q.ids {
        push_sql_where(needs_where, builder);
        builder.push("kits.id = ANY(");
        builder.push_bind(ids);
        builder.push(")");
    }
}

fn append_token_primary<'a>(
    builder: &mut QueryBuilder<'a, Postgres>,
    needs_where: &mut bool,
    plan: &KitSearchPlan,
) {
    if !plan.has_tokens {
        return;
    }
    for ((tok, like), &word_start) in plan
        .norm_tokens
        .iter()
        .zip(&plan.like_binds)
        .zip(&plan.word_start_only)
    {
        push_sql_where(needs_where, builder);
        builder.push("(");
        if !word_start {
            builder.push("(kits.search_words LIKE '%' || ");
            builder.push_bind(like.clone());
            builder.push(" || '%' ESCAPE '\\' OR kits.search_compact LIKE '%' || ");
            builder.push_bind(like.clone());
            builder.push(" || '%' ESCAPE '\\')");
        } else {
            builder.push("kits.search_words ~ ('(^| )' || ");
            builder.push_bind(tok.clone());
            builder.push(")");
        }
        builder.push(")");
    }
}

fn append_token_fuzzy<'a>(
    builder: &mut QueryBuilder<'a, Postgres>,
    needs_where: &mut bool,
    plan: &KitSearchPlan,
) {
    for tok in &plan.norm_tokens {
        push_sql_where(needs_where, builder);
        builder.push("word_similarity(");
        builder.push_bind(tok.clone());
        builder.push(", kits.search_words) >= 0.5");
    }
}

fn append_relevance_score(
    builder: &mut QueryBuilder<'_, Postgres>,
    plan: &KitSearchPlan,
) {
    builder.push(" (0");
    if plan.has_tokens {
        builder.push(" + CASE WHEN ");
        for (i, tok) in plan.norm_tokens.iter().enumerate() {
            if i > 0 {
                builder.push(" AND ");
            }
            builder.push("(position(");
            builder.push_bind(tok.clone());
            builder.push(" IN gunpla_norm(COALESCE(kits.name_en, ''))) > 0)");
        }
        builder.push(" THEN 3 ELSE 0 END");

        if let Some(first) = plan.norm_tokens.first() {
            builder.push(" + CASE WHEN (");
            builder.push(
                "array_to_string((string_to_array(",
            );
            builder.push(TITLE_PREFIX_STRIPPED);
            builder.push(", ' '))[1:3], ' ')",
            );
            builder.push(" LIKE '% ' || ");
            builder.push_bind(first.clone());
            builder.push(" || '%' OR split_part(");
            builder.push(TITLE_PREFIX_STRIPPED);
            builder.push(", ' ', 1) = ");
            builder.push_bind(first.clone());
            builder.push(") THEN 2 ELSE 0 END");
        }

        builder.push(
            " - CASE WHEN (kits.name ~* '(LIMITED|GUNDAM BASE|ガンダムベース)' OR kits.name_en ~* '(LIMITED|GUNDAM BASE|ガンダムベース)') THEN 2 ELSE 0 END",
        );

        if let Some(raw) = &plan.raw_query {
            builder.push(" + similarity(kits.search_words, gunpla_norm(");
            builder.push_bind(raw.clone());
            builder.push("))");
        }
    }
    builder.push(") ");
}

fn append_order(
    builder: &mut QueryBuilder<'_, Postgres>,
    plan: &KitSearchPlan,
    fuzzy: bool,
) {
    if fuzzy {
        if plan.sort == KitSort::Newest {
            builder.push(" ORDER BY kits.manual_ready_at IS NOT NULL DESC, kits.release_date DESC NULLS LAST, kits.id DESC");
            return;
        }
        builder.push(" ORDER BY fuzzy_score DESC, kits.manual_ready_at IS NOT NULL DESC");
    } else {
        builder.push(" ORDER BY kits.manual_ready_at IS NOT NULL DESC");
        if plan.sort == KitSort::Relevance && plan.has_tokens {
            builder.push(", relevance_score DESC");
        }
    }
    builder.push(", kits.release_date DESC NULLS LAST, kits.id DESC");
}

pub async fn list_kits(pool: &PgPool, q: &KitQuery) -> anyhow::Result<KitPage> {
    let plan = build_kit_search_plan(pool, q).await?;

    async fn count_for(
        pool: &PgPool,
        q: &KitQuery,
        plan: &KitSearchPlan,
        fuzzy: bool,
    ) -> anyhow::Result<i64> {
        let mut needs_where = true;

        let mut count_builder = QueryBuilder::new("SELECT COUNT(*)::bigint FROM kits");
        append_base_filters(&mut count_builder, &mut needs_where, q, plan);
        if fuzzy {
            append_token_fuzzy(&mut count_builder, &mut needs_where, plan);
        } else {
            append_token_primary(&mut count_builder, &mut needs_where, plan);
        }
        Ok(count_builder.build_query_scalar().fetch_one(pool).await?)
    }

    let mut fuzzy = false;
    let total = if !plan.has_tokens || q.ids.is_some() {
        count_for(pool, q, &plan, false).await?
    } else {
        let primary = count_for(pool, q, &plan, false).await?;
        if primary == 0 {
            fuzzy = true;
            count_for(pool, q, &plan, true).await?
        } else {
            primary
        }
    };

    let per_page = q.per_page.clamp(1, 100);
    let offset = (q.page.max(1) - 1).saturating_mul(per_page);

    let mut list_builder = QueryBuilder::new("SELECT kits.*, ");
    list_builder.push(STEP_COUNT_SQL);
    if fuzzy {
        list_builder.push(", (");
        for (i, tok) in plan.norm_tokens.iter().enumerate() {
            if i > 0 {
                list_builder.push(" + ");
            }
            list_builder.push("word_similarity(");
            list_builder.push_bind(tok.clone());
            list_builder.push(", kits.search_words)");
        }
        if plan.norm_tokens.is_empty() {
            list_builder.push("0");
        }
        list_builder.push(") AS fuzzy_score");
    } else if plan.sort == KitSort::Relevance && plan.has_tokens {
        list_builder.push(", ");
        append_relevance_score(&mut list_builder, &plan);
        list_builder.push(" AS relevance_score");
    }

    list_builder.push(" FROM kits");
    {
        let mut needs_where = true;
        append_base_filters(&mut list_builder, &mut needs_where, q, &plan);
        if fuzzy {
            append_token_fuzzy(&mut list_builder, &mut needs_where, &plan);
        } else {
            append_token_primary(&mut list_builder, &mut needs_where, &plan);
        }
    }

    append_order(&mut list_builder, &plan, fuzzy);
    list_builder.push(" LIMIT ");
    list_builder.push_bind(per_page);
    list_builder.push(" OFFSET ");
    list_builder.push_bind(offset);

    let kits = list_builder
        .build_query_as::<Kit>()
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(kit_with_flags)
        .collect();

    Ok(KitPage {
        items: kits,
        total,
        fuzzy,
    })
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
    .await?
    .into_iter()
    .map(kit_with_flags)
    .collect();
    Ok(kits)
}

pub async fn kits_without_manual(pool: &PgPool, limit: i64) -> anyhow::Result<Vec<Kit>> {
    let kits = sqlx::query_as::<_, Kit>(
        r#"
        SELECT * FROM kits
        WHERE pdf_url IS NOT NULL
          AND manual_ready_at IS NULL
          AND is_gunpla = true
        ORDER BY id
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(kit_with_flags)
    .collect();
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
            INSERT INTO steps (kit_id, page_no, step_no, seq, part, x, y, w, h, confidence, model)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(kit_id)
        .bind(step.page_no)
        .bind(step.step_no)
        .bind(step.seq)
        .bind(step.part)
        .bind(step.x)
        .bind(step.y)
        .bind(step.w)
        .bind(step.h)
        .bind(step.confidence)
        .bind(&step.model)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query("UPDATE kits SET manual_ready_at = NULL WHERE id = $1")
        .bind(kit_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(())
}

pub async fn list_steps(pool: &PgPool, kit_id: i64) -> anyhow::Result<Vec<Step>> {
    let steps = sqlx::query_as::<_, Step>(
        "SELECT * FROM steps WHERE kit_id = $1 ORDER BY seq, part",
    )
    .bind(kit_id)
    .fetch_all(pool)
    .await?;
    Ok(steps)
}

fn manual_ready(steps: &[Step], step_images: &[StepImage]) -> bool {
    let distinct_seq: HashSet<i32> = steps.iter().map(|s| s.seq).collect();
    if distinct_seq.len() < 3 {
        return false;
    }
    let imaged: HashSet<i32> = step_images.iter().map(|i| i.seq).collect();
    distinct_seq.iter().all(|seq| imaged.contains(seq))
}

async fn replace_kit_pages_tx(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    kit_id: i64,
    pages: &[Page],
) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM pages WHERE kit_id = $1")
        .bind(kit_id)
        .execute(&mut **tx)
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
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn replace_kit_steps_tx(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    kit_id: i64,
    steps: &[Step],
) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM steps WHERE kit_id = $1")
        .bind(kit_id)
        .execute(&mut **tx)
        .await?;
    for step in steps {
        sqlx::query(
            r#"
            INSERT INTO steps (kit_id, page_no, step_no, seq, part, x, y, w, h, confidence, model)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(kit_id)
        .bind(step.page_no)
        .bind(step.step_no)
        .bind(step.seq)
        .bind(step.part)
        .bind(step.x)
        .bind(step.y)
        .bind(step.w)
        .bind(step.h)
        .bind(step.confidence)
        .bind(&step.model)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

async fn object_keys_for_kit(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    kit_id: i64,
) -> anyhow::Result<Vec<String>> {
    let step_keys: Vec<String> = sqlx::query_scalar(
        "SELECT object_key FROM step_images WHERE kit_id = $1",
    )
    .bind(kit_id)
    .fetch_all(&mut **tx)
    .await?;
    let page_keys: Vec<String> = sqlx::query_scalar(
        "SELECT object_key FROM page_images WHERE kit_id = $1",
    )
    .bind(kit_id)
    .fetch_all(&mut **tx)
    .await?;
    let mut keys = step_keys;
    keys.extend(page_keys);
    Ok(keys)
}

pub async fn publish_kit(
    pool: &PgPool,
    kit_id: i64,
    pages: &[Page],
    steps: &[Step],
    step_images: &[StepImage],
    page_images: &[PageImage],
) -> anyhow::Result<Vec<String>> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT 1 FROM kits WHERE id = $1 FOR UPDATE")
        .bind(kit_id)
        .execute(&mut *tx)
        .await?;

    let old_keys = object_keys_for_kit(&mut tx, kit_id).await?;

    replace_kit_pages_tx(&mut tx, kit_id, pages).await?;
    replace_kit_steps_tx(&mut tx, kit_id, steps).await?;

    sqlx::query("DELETE FROM step_images WHERE kit_id = $1")
        .bind(kit_id)
        .execute(&mut *tx)
        .await?;
    for image in step_images {
        sqlx::query(
            r#"
            INSERT INTO step_images (kit_id, seq, width_px, height_px, object_key)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(kit_id)
        .bind(image.seq)
        .bind(image.width_px)
        .bind(image.height_px)
        .bind(&image.object_key)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query("DELETE FROM page_images WHERE kit_id = $1")
        .bind(kit_id)
        .execute(&mut *tx)
        .await?;
    for image in page_images {
        sqlx::query(
            r#"
            INSERT INTO page_images (kit_id, page_no, width_px, height_px, object_key)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(kit_id)
        .bind(image.page_no)
        .bind(image.width_px)
        .bind(image.height_px)
        .bind(&image.object_key)
        .execute(&mut *tx)
        .await?;
    }

    if manual_ready(steps, step_images) {
        sqlx::query("UPDATE kits SET manual_ready_at = now() WHERE id = $1")
            .bind(kit_id)
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query("UPDATE kits SET manual_ready_at = NULL WHERE id = $1")
            .bind(kit_id)
            .execute(&mut *tx)
            .await?;
    }

    let mut new_key_set: HashSet<&str> = HashSet::new();
    for image in step_images {
        new_key_set.insert(image.object_key.as_str());
    }
    for image in page_images {
        new_key_set.insert(image.object_key.as_str());
    }

    let stale: Vec<String> = old_keys
        .into_iter()
        .filter(|k| !new_key_set.contains(k.as_str()))
        .collect();

    tx.commit().await?;
    Ok(stale)
}

pub async fn build_data(
    pool: &PgPool,
    kit_id: i64,
) -> anyhow::Result<Option<(Kit, Vec<Step>, Vec<StepImage>, Vec<PageImage>)>> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *tx)
        .await?;

    let kit = sqlx::query_as::<_, Kit>("SELECT * FROM kits WHERE id = $1")
        .bind(kit_id)
        .fetch_optional(&mut *tx)
        .await?;

    let Some(kit) = kit else {
        tx.rollback().await?;
        return Ok(None);
    };
    if kit.manual_ready_at.is_none() {
        tx.rollback().await?;
        return Ok(None);
    }
    let kit = kit_with_flags(kit);

    let steps = sqlx::query_as::<_, Step>(
        "SELECT * FROM steps WHERE kit_id = $1 ORDER BY seq, part",
    )
    .bind(kit_id)
    .fetch_all(&mut *tx)
    .await?;

    let step_images = sqlx::query_as::<_, StepImage>(
        "SELECT * FROM step_images WHERE kit_id = $1 ORDER BY seq",
    )
    .bind(kit_id)
    .fetch_all(&mut *tx)
    .await?;

    let page_images = sqlx::query_as::<_, PageImage>(
        "SELECT * FROM page_images WHERE kit_id = $1 ORDER BY page_no",
    )
    .bind(kit_id)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Some((kit, steps, step_images, page_images)))
}