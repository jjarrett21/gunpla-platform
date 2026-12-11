use gunpla_scraper::crawl::{run, CrawlOpts, PageSource};
use gunpla_db::{get_kit, kit_exists, upsert_kit, Kit};
use sqlx::PgPool;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    fs::read_to_string(path).expect("read fixture")
}

struct FakeSource {
    index_html: String,
    detail_html: String,
    index_fetches: Arc<AtomicU32>,
    detail_fetches: Arc<AtomicU32>,
}

impl FakeSource {
    fn new() -> Self {
        Self {
            index_html: fixture("index_page1.html"),
            detail_html: fixture("detail_5545_mg_zaku.html"),
            index_fetches: Arc::new(AtomicU32::new(0)),
            detail_fetches: Arc::new(AtomicU32::new(0)),
        }
    }
}

struct PagedSource {
    page_html: String,
    empty_after_page: u32,
    index_fetches: Arc<AtomicU32>,
    detail_html: String,
    detail_fetches: Arc<AtomicU32>,
}

impl PageSource for PagedSource {
    async fn index(&self, page: u32) -> anyhow::Result<String> {
        self.index_fetches.fetch_add(1, Ordering::SeqCst);
        if page > self.empty_after_page {
            Ok(String::new())
        } else {
            Ok(self.page_html.clone())
        }
    }

    async fn detail(&self, _id: i64) -> anyhow::Result<String> {
        self.detail_fetches.fetch_add(1, Ordering::SeqCst);
        Ok(self.detail_html.clone())
    }
}

impl PageSource for FakeSource {
    async fn index(&self, _page: u32) -> anyhow::Result<String> {
        self.index_fetches.fetch_add(1, Ordering::SeqCst);
        Ok(self.index_html.clone())
    }

    async fn detail(&self, _id: i64) -> anyhow::Result<String> {
        self.detail_fetches.fetch_add(1, Ordering::SeqCst);
        Ok(self.detail_html.clone())
    }
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn stops_when_page_repeats(pool: PgPool) -> sqlx::Result<()> {
    let src = FakeSource::new();
    let opts = CrawlOpts {
        limit: None,
        refresh: false,
        start_page: 1,
    };
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), run(&src, &pool, opts))
        .await;
    assert!(result.is_ok(), "crawl should finish within 5s");
    result.unwrap().unwrap();
    assert_eq!(src.index_fetches.load(Ordering::SeqCst), 2);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn limit_respected(pool: PgPool) -> sqlx::Result<()> {
    let src = FakeSource::new();
    run(
        &src,
        &pool,
        CrawlOpts {
            limit: Some(3),
            refresh: false,
            start_page: 1,
        },
    )
    .await
    .unwrap();

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*)::bigint FROM kits")
        .fetch_one(&pool)
        .await?;
    assert_eq!(count.0, 3);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn resume_skips_existing(pool: PgPool) -> sqlx::Result<()> {
    let src = FakeSource::new();
    let opts = CrawlOpts {
        limit: Some(3),
        refresh: false,
        start_page: 1,
    };
    run(&src, &pool, opts.clone()).await.unwrap();
    let first_detail_fetches = src.detail_fetches.load(Ordering::SeqCst);
    assert_eq!(first_detail_fetches, 3);

    src.detail_fetches.store(0, Ordering::SeqCst);
    run(&src, &pool, opts).await.unwrap();
    assert_eq!(
        src.detail_fetches.load(Ordering::SeqCst),
        3,
        "limit counts new kits only; resumes past existing rows"
    );

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*)::bigint FROM kits")
        .fetch_one(&pool)
        .await?;
    assert_eq!(count.0, 6);
    assert!(kit_exists(&pool, 5751).await.unwrap());
    Ok(())
}
#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn stops_on_empty_index_page(pool: PgPool) -> sqlx::Result<()> {
    let src = PagedSource {
        page_html: fixture("index_page1.html"),
        empty_after_page: 1,
        index_fetches: Arc::new(AtomicU32::new(0)),
        detail_html: fixture("detail_5545_mg_zaku.html"),
        detail_fetches: Arc::new(AtomicU32::new(0)),
    };
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        run(
            &src,
            &pool,
            CrawlOpts {
                limit: None,
                refresh: false,
                start_page: 1,
            },
        ),
    )
    .await
    .expect("crawl should finish")
    .unwrap();
    assert_eq!(src.index_fetches.load(Ordering::SeqCst), 2);
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn limit_counts_new_upserts_only(pool: PgPool) -> sqlx::Result<()> {
    let items = gunpla_scraper::parse::parse_index(&fixture("index_page1.html"));
    for item in items.iter().take(5) {
        let kit = gunpla_db::Kit {
            id: item.id,
            name: item.name.clone(),
            name_en: item.name_en.clone(),
            product_code: format!("seed-{}", item.id),
            brand: "HG".to_string(),
            series: "機動戦士ガンダム".to_string(),
            grade: Some("HG".to_string()),
            is_gunpla: true,
            release_date: None,
            image_url: item.image_url.clone(),
            pdf_url: None,
            page_count: None,
            crawled_at: chrono::Utc::now(),
            manual_ready_at: None,
            has_manual: false,
            step_count: 0,
        };
        gunpla_db::upsert_kit(&pool, &kit).await.unwrap();
    }

    let src = FakeSource::new();
    run(
        &src,
        &pool,
        CrawlOpts {
            limit: Some(3),
            refresh: false,
            start_page: 1,
        },
    )
    .await
    .unwrap();

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*)::bigint FROM kits")
        .fetch_one(&pool)
        .await?;
    assert_eq!(count.0, 8);
    assert_eq!(src.detail_fetches.load(Ordering::SeqCst), 3);
    Ok(())
}

const REFRESH_KIT_ID: i64 = 99_001;

const INDEX_NO_NAME_EN: &str = r#"
<html><body>
<div class="bl_result_item"><a href="/menus/detail/99001">
<div class="bl_result_img"><img src="https://example.com/99001.jpg"></div>
<div class="bl_result_detail">
<div class="bl_result_name">限定キット</div>
</div>
</a></div>
</body></html>
"#;

const DETAIL_NO_GRADE_IN_TITLE: &str = r#"
<html><body>
<h2 class="el_title"><span>限定キット</span></h2>
<div class="bl_detail_img"><img src="https://example.com/detail.jpg"></div>
<dl class="bl_detail_box_item"><dt>品番</dt><dd>REF-99001</dd></dl>
<dl class="bl_detail_box_item"><dt>ブランド</dt><dd>その他</dd></dl>
<dl class="bl_detail_box_item"><dt>作品</dt><dd>機動戦士ガンダム</dd></dl>
</body></html>
"#;

struct FixedHtmlSource {
    index_html: String,
    detail_html: String,
}

impl PageSource for FixedHtmlSource {
    async fn index(&self, _page: u32) -> anyhow::Result<String> {
        Ok(self.index_html.clone())
    }

    async fn detail(&self, _id: i64) -> anyhow::Result<String> {
        Ok(self.detail_html.clone())
    }
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn refresh_keeps_grade_from_stored_name_en_when_index_omits_english(
    pool: PgPool,
) -> sqlx::Result<()> {
    let kit = Kit {
        id: REFRESH_KIT_ID,
        name: "限定キット".to_string(),
        name_en: Some("HGUC 1/144 GELGOOG".to_string()),
        product_code: "ref-99001".to_string(),
        brand: "その他".to_string(),
        series: "機動戦士ガンダム".to_string(),
        grade: Some("HG".to_string()),
        is_gunpla: true,
        release_date: None,
        image_url: "https://example.com/99001.jpg".to_string(),
        pdf_url: None,
        page_count: None,
        crawled_at: chrono::Utc::now(),
        manual_ready_at: None,
        has_manual: false,
        step_count: 0,
    };
    upsert_kit(&pool, &kit).await.unwrap();

    let src = FixedHtmlSource {
        index_html: INDEX_NO_NAME_EN.to_string(),
        detail_html: DETAIL_NO_GRADE_IN_TITLE.to_string(),
    };
    run(
        &src,
        &pool,
        CrawlOpts {
            limit: Some(1),
            refresh: true,
            start_page: 1,
        },
    )
    .await
    .unwrap();

    assert_eq!(
        get_kit(&pool, REFRESH_KIT_ID)
            .await
            .unwrap()
            .unwrap()
            .grade
            .as_deref(),
        Some("HG")
    );
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn bad_detail_page_is_skipped_not_fatal(pool: PgPool) -> sqlx::Result<()> {
    let mut src = FakeSource::new();
    src.detail_html = "<html><body>maintenance</body></html>".into();
    run(&src, &pool, CrawlOpts { limit: Some(3), refresh: false, start_page: 1 }).await.unwrap();
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*)::bigint FROM kits").fetch_one(&pool).await?;
    assert_eq!(count.0, 0);
    Ok(())
}
