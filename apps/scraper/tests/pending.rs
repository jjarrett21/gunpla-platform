use chrono::Utc;
use gunpla_db::{upsert_kit, Kit};
use gunpla_scraper::pending::pending_kit_ids;
use sqlx::PgPool;

fn sample_kit(id: i64, pdf: bool, gunpla: bool) -> Kit {
    Kit {
        id,
        name: format!("kit {id}"),
        name_en: None,
        product_code: format!("pc-{id}"),
        brand: "MG".to_string(),
        series: "test".to_string(),
        grade: Some("MG".to_string()),
        is_gunpla: gunpla,
        release_date: None,
        image_url: format!("https://example.com/{id}.jpg"),
        pdf_url: pdf.then(|| format!("https://manual.example/{id}.pdf")),
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
        step_count: 0,
    }
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn pending_lists_unready_kits(pool: PgPool) -> sqlx::Result<()> {
    upsert_kit(&pool, &sample_kit(1001, true, true))
        .await
        .unwrap();
    upsert_kit(&pool, &sample_kit(1002, true, true))
        .await
        .unwrap();
    upsert_kit(&pool, &sample_kit(1003, false, true))
        .await
        .unwrap();
    upsert_kit(&pool, &sample_kit(1004, true, false))
        .await
        .unwrap();
    upsert_kit(&pool, &sample_kit(1005, true, true))
        .await
        .unwrap();

    sqlx::query("UPDATE kits SET manual_ready_at = now() WHERE id = 1005")
        .execute(&pool)
        .await?;

    let ids = pending_kit_ids(&pool, 10).await.unwrap();
    assert_eq!(ids, vec![1001, 1002]);

    let limited = pending_kit_ids(&pool, 1).await.unwrap();
    assert_eq!(limited, vec![1001]);
    Ok(())
}