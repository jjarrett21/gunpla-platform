use chrono::Utc;
use gunpla_db::{replace_pages, upsert_kit, Kit, Page};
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
        step_count: 0,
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

fn kit_with_pages(id: i64) -> Kit {
    Kit {
        id,
        name: format!("kit {id}"),
        name_en: None,
        product_code: format!("pc-{id}"),
        brand: "HG".to_string(),
        series: "test".to_string(),
        grade: Some("HG".to_string()),
        is_gunpla: true,
        release_date: None,
        image_url: format!("https://example.com/{id}.jpg"),
        pdf_url: Some(format!("https://manual.example/{id}.pdf")),
        page_count: Some(1),
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
        step_count: 0,
    }
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn bulk_steps_exits_nonzero_when_all_fail(pool: PgPool) -> sqlx::Result<()> {
    for id in [7701_i64, 7702] {
        upsert_kit(&pool, &kit_with_pages(id)).await.unwrap();
        replace_pages(
            &pool,
            id,
            &[Page {
                kit_id: id,
                page_no: 1,
                width_px: 100,
                height_px: 100,
                image_path: format!("/nonexistent/pages/{id}/1.png"),
            }],
        )
        .await
        .unwrap();
    }

    let err = run(
        &pool,
        StepsOpts {
            kit_id: None,
            limit: Some(2),
            detector: Detector::Cv,
        },
        &repo_root(),
    )
    .await
    .unwrap_err();
    assert!(err.to_string().contains("steps failed for 2 kit"));
    Ok(())
}