use chrono::Utc;
use gunpla_db::{upsert_kit, Kit};
use gunpla_scraper::pages::repo_root;
use gunpla_scraper::steps::{run, Detector, StepsOpts};
use sqlx::PgPool;

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn single_kit_without_pages_fails(pool: PgPool) -> sqlx::Result<()> {
    let kit = Kit {
        id: 8888,
        name: "no pages kit".to_string(),
        name_en: None,
        product_code: "8888".to_string(),
        brand: "HG".to_string(),
        series: "test".to_string(),
        grade: Some("HG".to_string()),
        is_gunpla: true,
        release_date: None,
        image_url: "https://example.com/8888.jpg".to_string(),
        pdf_url: Some("https://manual.example/8888.pdf".to_string()),
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
    };
    upsert_kit(&pool, &kit).await.unwrap();

    let err = run(
        &pool,
        StepsOpts {
            kit_id: Some(8888),
            limit: None,
            detector: Detector::Cv,
        },
        &repo_root(),
    )
    .await
    .unwrap_err();
    assert!(err.to_string().contains("no pages"));
    Ok(())
}