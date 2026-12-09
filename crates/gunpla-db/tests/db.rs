use chrono::Utc;
use gunpla_db::{get_kit, list_kits, list_steps, replace_pages, replace_steps, set_name_en, upsert_kit, Kit, KitQuery, Page, Step};
use sqlx::PgPool;

fn sample_kit(id: i64, name: &str, name_en: Option<&str>, product_code: &str, is_gunpla: bool) -> Kit {
    Kit {
        id,
        name: name.to_string(),
        name_en: name_en.map(|s| s.to_string()),
        product_code: product_code.to_string(),
        brand: "MG".to_string(),
        series: "機動戦士ガンダムSEED DESTINY".to_string(),
        grade: Some("MG".to_string()),
        is_gunpla,
        release_date: Some("2026-09".to_string()),
        image_url: "https://bandai-hobby.net/images/2815193.jpg".to_string(),
        pdf_url: Some(format!("https://manual.bandai-hobby.net/pdf/{id}.pdf")),
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn upsert_kit_inserts_then_updates(pool: PgPool) -> sqlx::Result<()> {
    let mut kit = sample_kit(5545, "original name", None, "2815193", true);
    upsert_kit(&pool, &kit).await.unwrap();

    kit.name = "updated name".to_string();
    upsert_kit(&pool, &kit).await.unwrap();

    let got = get_kit(&pool, 5545).await.unwrap().expect("kit exists");
    assert_eq!(got.name, "updated name");

    let (_, total) = list_kits(
        &pool,
        &KitQuery {
            q: None,
            grade: None,
            gunpla_only: false,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();
    assert_eq!(total, 1);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn upsert_keeps_existing_name_en(pool: PgPool) -> sqlx::Result<()> {
    let kit = sample_kit(5545, "MG 1/100", None, "2815193", true);
    upsert_kit(&pool, &kit).await.unwrap();
    set_name_en(&pool, 5545, "MG Blaze Zaku Phantom").await.unwrap();

    let mut kit2 = sample_kit(5545, "MG 1/100", None, "2815193", true);
    kit2.name_en = None;
    upsert_kit(&pool, &kit2).await.unwrap();

    let got = get_kit(&pool, 5545).await.unwrap().expect("kit exists");
    assert_eq!(got.name_en.as_deref(), Some("MG Blaze Zaku Phantom"));
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn list_kits_matches_name_en_name_and_code(pool: PgPool) -> sqlx::Result<()> {
    let kit = sample_kit(
        5545,
        "MG 1/100 ブレイズザクファントム",
        Some("MG Blaze Zaku Phantom"),
        "2815193",
        true,
    );
    upsert_kit(&pool, &kit).await.unwrap();

    for q in ["zaku", "ザク", "2815193"] {
        let (kits, total) = list_kits(
            &pool,
            &KitQuery {
                q: Some(q.to_string()),
                grade: None,
                gunpla_only: false,
                page: 1,
                per_page: 100,
            },
        )
        .await
        .unwrap();
        assert_eq!(total, 1, "query {q}");
        assert_eq!(kits.len(), 1);
    }

    let (_, total) = list_kits(
        &pool,
        &KitQuery {
            q: Some("barbatos".to_string()),
            grade: None,
            gunpla_only: false,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();
    assert_eq!(total, 0);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn list_kits_gunpla_only_and_paging(pool: PgPool) -> sqlx::Result<()> {
    for i in 0..30 {
        let is_gunpla = i < 25;
        let kit = sample_kit(i as i64, &format!("kit {i}"), None, &format!("code{i}"), is_gunpla);
        upsert_kit(&pool, &kit).await.unwrap();
    }

    let (_, total) = list_kits(
        &pool,
        &KitQuery {
            q: None,
            grade: None,
            gunpla_only: true,
            page: 1,
            per_page: 100,
        },
    )
    .await
    .unwrap();
    assert_eq!(total, 25);

    let (page2, total2) = list_kits(
        &pool,
        &KitQuery {
            q: None,
            grade: None,
            gunpla_only: true,
            page: 2,
            per_page: 24,
        },
    )
    .await
    .unwrap();
    assert_eq!(total2, 25);
    assert_eq!(page2.len(), 1);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn replace_steps_is_idempotent(pool: PgPool) -> sqlx::Result<()> {
    let kit = sample_kit(5545, "kit", None, "2815193", true);
    upsert_kit(&pool, &kit).await.unwrap();

    let steps = vec![
        Step {
            kit_id: 5545,
            seq: 0,
            part: 0,
            step_no: 1,
            page_no: 1,
            x: 0.1,
            y: 0.1,
            w: 0.2,
            h: 0.2,
            confidence: 0.9,
            model: "cv".to_string(),
        },
        Step {
            kit_id: 5545,
            seq: 1,
            part: 0,
            step_no: 2,
            page_no: 1,
            x: 0.3,
            y: 0.3,
            w: 0.2,
            h: 0.2,
            confidence: 0.9,
            model: "cv".to_string(),
        },
        Step {
            kit_id: 5545,
            seq: 2,
            part: 0,
            step_no: 3,
            page_no: 2,
            x: 0.5,
            y: 0.5,
            w: 0.2,
            h: 0.2,
            confidence: 0.9,
            model: "cv".to_string(),
        },
    ];

    replace_steps(&pool, 5545, &steps).await.unwrap();
    replace_steps(&pool, 5545, &steps).await.unwrap();

    let listed = list_steps(&pool, 5545).await.unwrap();
    assert_eq!(listed.len(), 3);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn replace_pages_sets_page_count(pool: PgPool) -> sqlx::Result<()> {
    use gunpla_db::kits_needing_pages;

    let kit = sample_kit(5545, "kit", None, "2815193", true);
    upsert_kit(&pool, &kit).await.unwrap();

    let needing = kits_needing_pages(&pool, 10).await.unwrap();
    assert!(needing.iter().any(|k| k.id == 5545));

    let pages = vec![
        Page {
            kit_id: 5545,
            page_no: 1,
            width_px: 100,
            height_px: 200,
            image_path: "data/pages/5545/1.png".to_string(),
        },
        Page {
            kit_id: 5545,
            page_no: 2,
            width_px: 100,
            height_px: 200,
            image_path: "data/pages/5545/2.png".to_string(),
        },
    ];
    replace_pages(&pool, 5545, &pages).await.unwrap();

    let got = get_kit(&pool, 5545).await.unwrap().expect("kit");
    assert_eq!(got.page_count, Some(2));

    let needing_after = kits_needing_pages(&pool, 10).await.unwrap();
    assert!(!needing_after.iter().any(|k| k.id == 5545));
    Ok(())
}
fn q(term: &str, page: i64) -> KitQuery {
    KitQuery { q: Some(term.to_string()), grade: None, gunpla_only: false, page, per_page: 24 }
}

fn page(kit_id: i64, page_no: i64) -> Page {
    Page { kit_id, page_no, width_px: 10, height_px: 10, image_path: format!("{kit_id}/{page_no}.png") }
}

#[sqlx::test(migrations = "./migrations")]
async fn search_wildcards_are_literal(pool: PgPool) -> sqlx::Result<()> {
    upsert_kit(&pool, &sample_kit(1, "MG Zaku", None, "111", true)).await.unwrap();
    upsert_kit(&pool, &sample_kit(2, "HG 100% Gundam", None, "222", true)).await.unwrap();
    assert_eq!(list_kits(&pool, &q("%", 1)).await.unwrap().1, 1);
    assert_eq!(list_kits(&pool, &q("_", 1)).await.unwrap().1, 0);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn huge_or_zero_page_does_not_panic(pool: PgPool) -> sqlx::Result<()> {
    upsert_kit(&pool, &sample_kit(1, "MG Zaku", None, "111", true)).await.unwrap();
    assert_eq!(list_kits(&pool, &q("zaku", i64::MAX)).await.unwrap().0.len(), 0);
    assert_eq!(list_kits(&pool, &q("zaku", 0)).await.unwrap().0.len(), 1);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn replace_pages_uses_given_kit_id(pool: PgPool) -> sqlx::Result<()> {
    upsert_kit(&pool, &sample_kit(1, "a", None, "1", true)).await.unwrap();
    upsert_kit(&pool, &sample_kit(2, "b", None, "2", true)).await.unwrap();
    replace_pages(&pool, 1, &[page(2, 1)]).await.unwrap();
    assert_eq!(gunpla_db::pages_for_kit(&pool, 1).await.unwrap().len(), 1);
    assert_eq!(gunpla_db::pages_for_kit(&pool, 2).await.unwrap().len(), 0);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn recrawl_keeps_page_count_for_same_pdf(pool: PgPool) -> sqlx::Result<()> {
    let kit = sample_kit(5545, "MG", None, "2815193", true);
    upsert_kit(&pool, &kit).await.unwrap();
    replace_pages(&pool, 5545, &[page(5545, 1), page(5545, 2)]).await.unwrap();
    upsert_kit(&pool, &kit).await.unwrap();
    assert_eq!(get_kit(&pool, 5545).await.unwrap().unwrap().page_count, Some(2));
    let mut changed = kit.clone();
    changed.pdf_url = Some("https://manual.bandai-hobby.net/pdf/9999.pdf".into());
    upsert_kit(&pool, &changed).await.unwrap();
    assert_eq!(get_kit(&pool, 5545).await.unwrap().unwrap().page_count, None);
    Ok(())
}
