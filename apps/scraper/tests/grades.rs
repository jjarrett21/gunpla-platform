use chrono::Utc;
use gunpla_db::{get_kit, upsert_kit, Kit};
use gunpla_scraper::grades::backfill_null_grades;
use sqlx::PgPool;

fn sample_kit(id: i64, grade: Option<&str>, name_en: Option<&str>) -> Kit {
    Kit {
        id,
        name: format!("kit {id}"),
        name_en: name_en.map(|s| s.to_string()),
        product_code: format!("pc-{id}"),
        brand: "その他".to_string(),
        series: "機動戦士ガンダム".to_string(),
        grade: grade.map(|s| s.to_string()),
        is_gunpla: true,
        release_date: None,
        image_url: format!("https://example.com/{id}.jpg"),
        pdf_url: None,
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
        step_count: 0,
    }
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn backfill_sets_only_null_grades(pool: PgPool) -> sqlx::Result<()> {
    let mut k1 = sample_kit(9001, None, Some("HGUC 1/144 GELGOOG"));
    k1.brand = "その他".to_string();
    upsert_kit(&pool, &k1).await.unwrap();

    let mut k2 = sample_kit(9002, None, Some("30MM 1/144 OPTION ARMOR"));
    upsert_kit(&pool, &k2).await.unwrap();

    let k3 = sample_kit(9003, Some("MG"), Some("HG 1/144 Foo"));
    upsert_kit(&pool, &k3).await.unwrap();

    backfill_null_grades(&pool).await.unwrap();

    assert_eq!(
        get_kit(&pool, 9001)
            .await
            .unwrap()
            .unwrap()
            .grade
            .as_deref(),
        Some("HG")
    );
    assert_eq!(get_kit(&pool, 9002).await.unwrap().unwrap().grade, None);
    assert_eq!(
        get_kit(&pool, 9003)
            .await
            .unwrap()
            .unwrap()
            .grade
            .as_deref(),
        Some("MG")
    );
    Ok(())
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn backfill_update_skips_when_grade_already_set(pool: PgPool) -> sqlx::Result<()> {
    let mut k = sample_kit(9010, None, Some("HGUC 1/144 GELGOOG"));
    k.brand = "その他".to_string();
    upsert_kit(&pool, &k).await.unwrap();

    sqlx::query("UPDATE kits SET grade = 'MG' WHERE id = 9010")
        .execute(&pool)
        .await?;

    let result = sqlx::query("UPDATE kits SET grade = $2 WHERE id = $1 AND grade IS NULL")
        .bind(9010i64)
        .bind("HG")
        .execute(&pool)
        .await?;
    assert_eq!(result.rows_affected(), 0);
    assert_eq!(
        get_kit(&pool, 9010)
            .await
            .unwrap()
            .unwrap()
            .grade
            .as_deref(),
        Some("MG")
    );
    Ok(())
}