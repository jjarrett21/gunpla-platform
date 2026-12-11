use chrono::Utc;
use gunpla_db::{upsert_kit, Kit};
use sqlx::PgPool;

fn wing_zero_kit(id: i64) -> Kit {
    Kit {
        id,
        name: "ウイングガンダムゼロ EW".to_string(),
        name_en: Some("MG 1/100 WING GUNDAM ZERO EW".to_string()),
        product_code: format!("code-{id}"),
        brand: "MG".to_string(),
        series: "機動戦士ガンダムW".to_string(),
        grade: Some("MG".to_string()),
        is_gunpla: true,
        release_date: None,
        image_url: format!("https://example.com/{id}.jpg"),
        pdf_url: None,
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn norm_handles_greek_roman_and_punctuation(pool: PgPool) -> sqlx::Result<()> {
    let greek: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("ν GUNDAM Ver.Ka")
        .fetch_one(&pool)
        .await?;
    assert_eq!(greek, "nu gundam ver ka");

    let roman: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("ZAKU Ⅱ")
        .fetch_one(&pool)
        .await?;
    assert_eq!(roman, "zaku ii");

    let code: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("RX-78-2")
        .fetch_one(&pool)
        .await?;
    assert_eq!(code, "rx 78 2");

    let kana: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("ガンダム・エアリアル")
        .fetch_one(&pool)
        .await?;
    assert_eq!(kana, "ガンダム エアリアル");

    let symbols: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("ガンダム★【エアリアル】")
        .fetch_one(&pool)
        .await?;
    assert_eq!(symbols, "ガンダム エアリアル");

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn trigger_fills_search_columns(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 42_001_i64;
    upsert_kit(&pool, &wing_zero_kit(kit_id)).await.unwrap();

    let search_words: String =
        sqlx::query_scalar("SELECT search_words FROM kits WHERE id = $1")
            .bind(kit_id)
            .fetch_one(&pool)
            .await?;
    assert!(
        search_words.contains("wing gundam zero"),
        "search_words = {search_words:?}"
    );

    let search_compact: String =
        sqlx::query_scalar("SELECT search_compact FROM kits WHERE id = $1")
            .bind(kit_id)
            .fetch_one(&pool)
            .await?;
    assert!(
        search_compact.contains("winggundamzero"),
        "search_compact = {search_compact:?}"
    );

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn update_refreshes_search_columns(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 42_002_i64;
    let mut kit = wing_zero_kit(kit_id);
    upsert_kit(&pool, &kit).await.unwrap();

    kit.name_en = Some("HG UNICORN GUNDAM".to_string());
    upsert_kit(&pool, &kit).await.unwrap();

    let search_words: String =
        sqlx::query_scalar("SELECT search_words FROM kits WHERE id = $1")
            .bind(kit_id)
            .fetch_one(&pool)
            .await?;
    assert!(
        search_words.contains("unicorn gundam"),
        "search_words = {search_words:?}"
    );
    assert!(
        !search_words.contains("wing gundam zero"),
        "search_words = {search_words:?}"
    );

    let search_compact: String =
        sqlx::query_scalar("SELECT search_compact FROM kits WHERE id = $1")
            .bind(kit_id)
            .fetch_one(&pool)
            .await?;
    assert!(
        search_compact.contains("unicorngundam") && !search_compact.contains("winggundamzero"),
        "search_compact = {search_compact:?}"
    );

    Ok(())
}