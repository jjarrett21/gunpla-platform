use chrono::Utc;
use gunpla_db::{
    get_kit, list_kits, replace_steps, upsert_kit, Kit, KitQuery, KitSort, Step,
};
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
        step_count: 0,
    }
}

async fn seed_acceptance_kits(pool: &PgPool) {
    let specs: [(i64, &str, Option<&str>, &str, Option<&str>); 10] = [
        (
            1,
            "ウイングガンダムゼロEW",
            Some("MG 1/100 WING GUNDAM ZERO EW"),
            "w1",
            Some("MG"),
        ),
        (2, "ザクII", Some("MG 1/100 ZAKU II Ver.2.0"), "z2", Some("MG")),
        (3, "ザクII HG", Some("HG 1/144 ZAKU II"), "z3", Some("HG")),
        (4, "HG 1/144 ガンダム・エアリアル", Some("HG 1/144 GUNDAM AERIAL"), "a4", Some("HG")),
        (
            5,
            "RX-78-2",
            Some("RG 1/144 RX-78-2 GUNDAM"),
            "rx5",
            Some("RG"),
        ),
        (
            6,
            "ストライクフリーダム",
            Some("HG 1/144 STRIKE FREEDOM GUNDAM"),
            "sf6",
            Some("HG"),
        ),
        (7, "νガンダム", Some("MG 1/100 ν GUNDAM Ver.Ka"), "nu7", Some("MG")),
        (
            8,
            "バルバトス",
            Some("HG 1/144 GUNDAM BARBATOS LUPUS"),
            "b8",
            Some("HG"),
        ),
        (
            9,
            "限定",
            Some("RG 1/144 THE GUNDAM BASE LIMITED RX-78-2 GUNDAM"),
            "gb9",
            Some("RG"),
        ),
        (
            10,
            "エアリアル改修型",
            Some("HG 1/144 GUNDAM AERIAL REBUILD"),
            "a10",
            Some("HG"),
        ),
    ];

    for (id, name, name_en, code, grade) in specs {
        let kit = Kit {
            id,
            name: name.to_string(),
            name_en: name_en.map(|s| s.to_string()),
            product_code: code.to_string(),
            brand: grade.unwrap_or("HG").to_string(),
            series: "series".to_string(),
            grade: grade.map(|s| s.to_string()),
            is_gunpla: true,
            release_date: Some(format!("2020-{id:02}")),
            image_url: format!("https://example.com/{id}.jpg"),
            pdf_url: None,
            page_count: None,
            crawled_at: Utc::now(),
            manual_ready_at: None,
            has_manual: false,
            step_count: 0,
        };
        upsert_kit(pool, &kit).await.unwrap();
    }

    sqlx::query(
        "UPDATE kits SET manual_ready_at = now() WHERE id BETWEEN 1 AND 9",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("UPDATE kits SET manual_ready_at = NULL WHERE id = 10")
        .execute(pool)
        .await
        .unwrap();
}

fn acceptance_query(q: &str) -> KitQuery {
    KitQuery {
        q: Some(q.to_string()),
        grade: None,
        gunpla_only: true,
        manual_only: true,
        sort: None,
        ids: None,
        page: 1,
        per_page: 100,
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn search_acceptance_table(pool: PgPool) -> sqlx::Result<()> {
    seed_acceptance_kits(&pool).await;

    let page = list_kits(&pool, &acceptance_query("wing zero"))
        .await
        .unwrap();
    assert_eq!(page.items.first().map(|k| k.id), Some(1));

    let page = list_kits(&pool, &acceptance_query("mg zaku"))
        .await
        .unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.items[0].id, 2);

    let page = list_kits(&pool, &acceptance_query("hg aerial"))
        .await
        .unwrap();
    assert_eq!(page.items.first().map(|k| k.id), Some(4));

    let page = list_kits(&pool, &acceptance_query("rx78"))
        .await
        .unwrap();
    assert!(page.items.len() >= 2);
    assert_eq!(page.items[0].id, 5);
    assert_eq!(page.items[1].id, 9);

    let page = list_kits(&pool, &acceptance_query("strikefreedom"))
        .await
        .unwrap();
    assert_eq!(page.items.first().map(|k| k.id), Some(6));

    let page = list_kits(&pool, &acceptance_query("nu gundam"))
        .await
        .unwrap();
    assert_eq!(page.items.first().map(|k| k.id), Some(7));

    let page = list_kits(&pool, &acceptance_query("barbatos lupis"))
        .await
        .unwrap();
    assert_eq!(page.items.first().map(|k| k.id), Some(8));
    assert!(page.fuzzy);

    let page = list_kits(&pool, &acceptance_query("エアリアル"))
        .await
        .unwrap();
    assert_eq!(page.items.first().map(|k| k.id), Some(4));
    assert!(!page.fuzzy);

    let page = list_kits(&pool, &acceptance_query("100%"))
        .await
        .unwrap();
    let hundred = list_kits(&pool, &acceptance_query("100"))
        .await
        .unwrap();
    let mut ids_pct: Vec<i64> = page.items.iter().map(|k| k.id).collect();
    let mut ids_100: Vec<i64> = hundred.items.iter().map(|k| k.id).collect();
    ids_pct.sort();
    ids_100.sort();
    assert_eq!(ids_pct, ids_100);
    assert!(!page.fuzzy);
    assert_eq!(ids_100, vec![1, 2, 7]);

    let page = list_kits(&pool, &acceptance_query("--"))
        .await
        .unwrap();
    assert_eq!(page.total, 9);
    assert!(!page.fuzzy);
    for w in page.items.windows(2) {
        let a = &w[0];
        let b = &w[1];
        let ord_ok = match (&a.release_date, &b.release_date) {
            (Some(ra), Some(rb)) => ra >= rb,
            (Some(_), None) => true,
            (None, None) => a.id >= b.id,
            (None, Some(_)) => false,
        };
        assert!(ord_ok, "newest order: {} before {}", a.id, b.id);
    }

    let mut q = acceptance_query("aerial");
    q.manual_only = false;
    let page = list_kits(&pool, &q).await.unwrap();
    assert!(page.items.len() >= 2);
    assert_eq!(page.items[0].id, 4);
    assert_eq!(page.items[1].id, 10);

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn ids_filter_returns_only_requested(pool: PgPool) -> sqlx::Result<()> {
    seed_acceptance_kits(&pool).await;

    let page = list_kits(
        &pool,
        &KitQuery {
            q: None,
            grade: None,
            gunpla_only: true,
            manual_only: false,
            sort: None,
            ids: Some(vec![3, 8, 999]),
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();

    assert_eq!(page.total, 2);
    let mut ids: Vec<i64> = page.items.iter().map(|k| k.id).collect();
    ids.sort();
    assert_eq!(ids, vec![3, 8]);

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn step_count_is_reported(pool: PgPool) -> sqlx::Result<()> {
    let kit = wing_zero_kit(77);
    upsert_kit(&pool, &kit).await.unwrap();

    let steps: Vec<Step> = (0..4)
        .map(|seq| Step {
            kit_id: 77,
            seq,
            part: 0,
            step_no: (seq + 1) as i64,
            page_no: 1,
            x: 0.0,
            y: 0.0,
            w: 0.1,
            h: 0.1,
            confidence: 1.0,
            model: "t".to_string(),
        })
        .collect();
    replace_steps(&pool, 77, &steps).await.unwrap();

    let got = get_kit(&pool, 77).await.unwrap().expect("kit");
    assert_eq!(got.step_count, 4);

    let page = list_kits(
        &pool,
        &KitQuery {
            q: None,
            grade: None,
            gunpla_only: false,
            manual_only: false,
            sort: None,
            ids: Some(vec![77]),
            page: 1,
            per_page: 10,
        },
    )
    .await
    .unwrap();
    assert_eq!(page.items[0].step_count, 4);

    Ok(())
}

async fn insert_gunpla(
    pool: &PgPool,
    id: i64,
    name: &str,
    name_en: Option<&str>,
    release_date: &str,
    manual_ready: bool,
) {
    let kit = Kit {
        id,
        name: name.to_string(),
        name_en: name_en.map(|s| s.to_string()),
        product_code: format!("p{id}"),
        brand: "HG".to_string(),
        series: "s".to_string(),
        grade: Some("HG".to_string()),
        is_gunpla: true,
        release_date: Some(release_date.to_string()),
        image_url: format!("https://example.com/{id}.jpg"),
        pdf_url: None,
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
        step_count: 0,
    };
    upsert_kit(pool, &kit).await.unwrap();
    if manual_ready {
        sqlx::query("UPDATE kits SET manual_ready_at = now() WHERE id = $1")
            .bind(id)
            .execute(pool)
            .await
            .unwrap();
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn sql_empty_norm_token_behaves_like_no_query(pool: PgPool) -> sqlx::Result<()> {
    insert_gunpla(&pool, 501, "kit a", Some("HG ALPHA"), "2024-01", true).await;
    insert_gunpla(&pool, 502, "kit b", Some("HG BETA"), "2024-02", true).await;

    let baseline = list_kits(
        &pool,
        &KitQuery {
            q: None,
            grade: None,
            gunpla_only: true,
            manual_only: false,
            sort: None,
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("١".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: false,
            sort: None,
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();

    assert_eq!(page.total, baseline.total);
    assert!(!page.fuzzy);
    let base_ids: Vec<i64> = baseline.items.iter().map(|k| k.id).collect();
    let got_ids: Vec<i64> = page.items.iter().map(|k| k.id).collect();
    assert_eq!(got_ids, base_ids);

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn explicit_relevance_without_tokens_uses_newest(pool: PgPool) -> sqlx::Result<()> {
    insert_gunpla(&pool, 511, "n/a", Some("HG OLD"), "2020-01", true).await;
    insert_gunpla(&pool, 512, "n/a", Some("HG NEW"), "2024-06", true).await;

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("/".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: false,
            sort: Some(KitSort::Relevance),
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();

    assert_eq!(page.total, 2);
    assert!(!page.fuzzy);
    assert_eq!(page.items[0].id, 512);
    assert_eq!(page.items[1].id, 511);

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn limited_penalty_checks_name_and_name_en(pool: PgPool) -> sqlx::Result<()> {
    insert_gunpla(
        &pool,
        521,
        "HG ZAKU II LIMITED",
        Some("HG ZAKU II"),
        "2024-01",
        true,
    )
    .await;
    insert_gunpla(
        &pool,
        522,
        "HG ZAKU II",
        Some("HG ZAKU II PLAIN"),
        "2024-01",
        true,
    )
    .await;
    insert_gunpla(
        &pool,
        523,
        "HG RX-78",
        Some("HG ガンダムベース限定 RX-78"),
        "2024-01",
        true,
    )
    .await;
    insert_gunpla(
        &pool,
        524,
        "HG RX-78 PLAIN",
        Some("HG RX-78 PLAIN"),
        "2024-01",
        true,
    )
    .await;

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("zaku".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: true,
            sort: Some(KitSort::Relevance),
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();
    assert_eq!(page.items.iter().map(|k| k.id).collect::<Vec<_>>(), vec![522, 521]);

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("rx-78".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: true,
            sort: Some(KitSort::Relevance),
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();
    assert_eq!(page.items.iter().map(|k| k.id).collect::<Vec<_>>(), vec![524, 523]);

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn fuzzy_sorts_similarity_before_manual_ready(pool: PgPool) -> sqlx::Result<()> {
    insert_gunpla(
        &pool,
        531,
        "n/a",
        Some("HG GUNDAM BARBATOS LUPUS"),
        "2024-01",
        true,
    )
    .await;
    insert_gunpla(
        &pool,
        532,
        "n/a",
        Some("HG GUNDAM BARBATOS LUPI"),
        "2024-02",
        false,
    )
    .await;

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("barbatos lupis".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: false,
            sort: None,
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();

    assert!(page.fuzzy);
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[0].id, 532);
    assert_eq!(page.items[1].id, 531);

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn relevance_similarity_uses_full_raw_query(pool: PgPool) -> sqlx::Result<()> {
    for (id, name_en, release) in [
        (541_i64, "MG 1/100 WING GUNDAM ZERO EW", "2024-01"),
        (542_i64, "MG 1/100 ZAKU II Ver.2.0", "2024-02"),
    ] {
        let kit = Kit {
            id,
            name: name_en.to_string(),
            name_en: Some(name_en.to_string()),
            product_code: format!("p{id}"),
            brand: "MG".to_string(),
            series: "s".to_string(),
            grade: Some("MG".to_string()),
            is_gunpla: true,
            release_date: Some(release.to_string()),
            image_url: format!("https://example.com/{id}.jpg"),
            pdf_url: None,
            page_count: None,
            crawled_at: Utc::now(),
            manual_ready_at: None,
            has_manual: false,
            step_count: 0,
        };
        upsert_kit(&pool, &kit).await.unwrap();
        sqlx::query("UPDATE kits SET manual_ready_at = now() WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await?;
    }

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("mg zaku".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: true,
            sort: Some(KitSort::Relevance),
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();

    assert_eq!(page.items.first().map(|k| k.id), Some(542));

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn norm_handles_greek_roman_and_punctuation(pool: PgPool) -> sqlx::Result<()> {
    let greek: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("ν GUNDAM Ver.Ka")
        .fetch_one(&pool)
        .await?;
    assert_eq!(greek, "nu gundam ver ka");

    let upper_nu: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("Ν GUNDAM")
        .fetch_one(&pool)
        .await?;
    let lower_nu: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("ν gundam")
        .fetch_one(&pool)
        .await?;
    assert_eq!(upper_nu, lower_nu);

    // Not a nu special case: all uppercase non-ASCII must lowercase under any DB locale.
    let sazabi: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("ΣΑΖΑΒΙ")
        .fetch_one(&pool)
        .await?;
    assert_eq!(sazabi, "σαζαβι");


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
#[sqlx::test(migrations = "./migrations")]
async fn single_char_token_matches_word_start_after_normalisation(pool: PgPool) -> sqlx::Result<()> {
    insert_gunpla(&pool, 1, "HG ν GUNDAM", Some("HG NU GUNDAM"), "2024-01", true).await;
    insert_gunpla(&pool, 2, "HG MAGNUM ZAKU", Some("HG MAGNUM ZAKU"), "2024-02", true).await;
    let mut q = acceptance_query("ν");
    q.manual_only = false;
    let page = list_kits(&pool, &q).await.unwrap();
    let ids: Vec<i64> = page.items.iter().map(|k| k.id).collect();
    assert_eq!(ids, vec![1]);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn fuzzy_explicit_newest_sort(pool: PgPool) -> sqlx::Result<()> {
    insert_gunpla(
        &pool,
        561,
        "n/a",
        Some("HG GUNDAM BARBATOS LUPI"),
        "2024-01",
        true,
    )
    .await;
    insert_gunpla(
        &pool,
        562,
        "n/a",
        Some("HG GUNDAM BARBATOS LUPUS"),
        "2024-06",
        true,
    )
    .await;

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("barbatos lupis".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: true,
            sort: Some(KitSort::Newest),
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();

    assert!(page.fuzzy);
    assert_eq!(page.items.first().map(|k| k.id), Some(562));

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn prefix_bonus_strips_grade_and_scale(pool: PgPool) -> sqlx::Result<()> {
    for (id, name_en) in [
        (571_i64, "MG 1/100 WING GUNDAM ZERO EW"),
        (572_i64, "OPTION PARTS WING GUNDAM ZERO"),
    ] {
        let kit = Kit {
            id,
            name: name_en.to_string(),
            name_en: Some(name_en.to_string()),
            product_code: format!("p{id}"),
            brand: "MG".to_string(),
            series: "s".to_string(),
            grade: Some("MG".to_string()),
            is_gunpla: true,
            release_date: Some("2024-01".to_string()),
            image_url: format!("https://example.com/{id}.jpg"),
            pdf_url: None,
            page_count: None,
            crawled_at: Utc::now(),
            manual_ready_at: None,
            has_manual: false,
            step_count: 0,
        };
        upsert_kit(&pool, &kit).await.unwrap();
        sqlx::query("UPDATE kits SET manual_ready_at = now() WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await?;
    }

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("MG 1/100 WING GUNDAM ZERO".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: true,
            sort: Some(KitSort::Relevance),
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();

    assert_eq!(page.items.first().map(|k| k.id), Some(571));
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn fullwidth_hg_grade_filter_matches_hg(pool: PgPool) -> sqlx::Result<()> {
    insert_gunpla(
        &pool,
        581,
        "n/a",
        Some("HG 1/144 GUNDAM AERIAL"),
        "2024-01",
        true,
    )
    .await;

    let full = list_kits(
        &pool,
        &KitQuery {
            q: Some("\u{ff28}\u{ff27}".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: true,
            sort: None,
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();
    let ascii = list_kits(
        &pool,
        &KitQuery {
            q: Some("HG".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: true,
            sort: None,
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();
    assert_eq!(full.total, ascii.total);

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn hirm_token_filters_grade(pool: PgPool) -> sqlx::Result<()> {
    let kit = Kit {
        id: 582,
        name: "hirm kit".to_string(),
        name_en: Some("HI-RESOLUTION MODEL CUSTOM KIT".to_string()),
        product_code: "h582".to_string(),
        brand: "HiRM".to_string(),
        series: "s".to_string(),
        grade: Some("HiRM".to_string()),
        is_gunpla: true,
        release_date: Some("2024-01".to_string()),
        image_url: "https://example.com/582.jpg".to_string(),
        pdf_url: None,
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
        step_count: 0,
    };
    upsert_kit(&pool, &kit).await.unwrap();
    sqlx::query("UPDATE kits SET manual_ready_at = now() WHERE id = 582")
        .execute(&pool)
        .await?;

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("hirm custom".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: true,
            sort: None,
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();
    assert_eq!(page.items.iter().map(|k| k.id).collect::<Vec<_>>(), vec![582]);

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn explicit_grade_param_overrides_query_grade_token(pool: PgPool) -> sqlx::Result<()> {
    insert_gunpla(
        &pool,
        583,
        "n/a",
        Some("HG 1/144 GUNDAM AERIAL"),
        "2024-01",
        true,
    )
    .await;
    insert_gunpla(
        &pool,
        584,
        "n/a",
        Some("MG 1/100 ZAKU II"),
        "2024-01",
        true,
    )
    .await;

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("mg zaku".to_string()),
            grade: Some("HG".to_string()),
            gunpla_only: true,
            manual_only: true,
            sort: None,
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();
    assert_eq!(page.total, 0);

    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn greek_nu_title_normalizes_like_lowercase_nu(pool: PgPool) -> sqlx::Result<()> {
    let kit = Kit {
        id: 585,
        name: "nu".to_string(),
        name_en: Some("Ν GUNDAM".to_string()),
        product_code: "nu585".to_string(),
        brand: "MG".to_string(),
        series: "s".to_string(),
        grade: Some("MG".to_string()),
        is_gunpla: true,
        release_date: Some("2024-01".to_string()),
        image_url: "https://example.com/585.jpg".to_string(),
        pdf_url: None,
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
        step_count: 0,
    };
    upsert_kit(&pool, &kit).await.unwrap();
    sqlx::query("UPDATE kits SET manual_ready_at = now() WHERE id = 585")
        .execute(&pool)
        .await?;

    let upper_norm: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("Ν GUNDAM")
        .fetch_one(&pool)
        .await?;
    let lower_norm: String = sqlx::query_scalar("SELECT gunpla_norm($1)")
        .bind("ν gundam")
        .fetch_one(&pool)
        .await?;
    assert_eq!(upper_norm, lower_norm);

    let page = list_kits(
        &pool,
        &KitQuery {
            q: Some("nu gundam".to_string()),
            grade: None,
            gunpla_only: true,
            manual_only: true,
            sort: None,
            ids: None,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();
    assert_eq!(page.items.iter().map(|k| k.id).collect::<Vec<_>>(), vec![585]);

    Ok(())
}
