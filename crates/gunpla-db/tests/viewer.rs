use chrono::Utc;
use gunpla_db::{
    build_data, publish_kit, replace_steps, upsert_kit, Kit, Step, StepImage,
};
use sqlx::PgPool;

fn sample_kit(id: i64) -> Kit {
    Kit {
        id,
        name: "test kit".to_string(),
        name_en: None,
        product_code: format!("code-{id}"),
        brand: "MG".to_string(),
        series: "機動戦士ガンダム".to_string(),
        grade: Some("MG".to_string()),
        is_gunpla: true,
        release_date: None,
        image_url: format!("https://example.com/{id}.jpg"),
        pdf_url: Some(format!("https://manual.example/{id}.pdf")),
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
        step_count: 0,
    }
}

fn step(kit_id: i64, seq: i32, part: i16, page_no: i64, step_no: i64) -> Step {
    Step {
        kit_id,
        seq,
        part,
        step_no,
        page_no,
        x: 0.1,
        y: 0.1,
        w: 0.2,
        h: 0.2,
        confidence: 0.9,
        model: "cv".to_string(),
    }
}

fn step_image(kit_id: i64, seq: i32, key: &str) -> StepImage {
    StepImage {
        kit_id,
        seq,
        width_px: 100,
        height_px: 200,
        object_key: key.to_string(),
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn publish_sets_ready_with_three_steps(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9001_i64;
    let mut kit = sample_kit(kit_id);
    kit.page_count = Some(84);
    upsert_kit(&pool, &kit).await.unwrap();

    let steps = vec![
        step(kit_id, 2, 0, 2, 3),
        step(kit_id, 0, 0, 1, 1),
        step(kit_id, 1, 0, 1, 2),
    ];
    let step_images = vec![
        step_image(kit_id, 0, "kits/9001/steps/0-aaaaaaaa.webp"),
        step_image(kit_id, 1, "kits/9001/steps/1-bbbbbbbb.webp"),
        step_image(kit_id, 2, "kits/9001/steps/2-cccccccc.webp"),
    ];

    publish_kit(&pool, kit_id, &[], &steps, &step_images, &[])
        .await
        .unwrap();

    let built = build_data(&pool, kit_id).await.unwrap().expect("ready kit");
    assert!(built.0.has_manual);
    assert_eq!(built.0.page_count, Some(84));
    assert_eq!(built.1.len(), 3);
    assert_eq!(built.1[0].seq, 0);
    assert_eq!(built.1[1].seq, 1);
    assert_eq!(built.1[2].seq, 2);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn publish_two_steps_not_ready(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9002_i64;
    upsert_kit(&pool, &sample_kit(kit_id)).await.unwrap();

    let steps = vec![step(kit_id, 0, 0, 1, 1), step(kit_id, 1, 0, 1, 2)];
    let step_images = vec![
        step_image(kit_id, 0, "kits/9002/steps/0-aaaaaaaa.webp"),
        step_image(kit_id, 1, "kits/9002/steps/1-bbbbbbbb.webp"),
    ];

    publish_kit(&pool, kit_id, &[], &steps, &step_images, &[])
        .await
        .unwrap();

    assert!(build_data(&pool, kit_id).await.unwrap().is_none());
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn missing_image_not_ready(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9003_i64;
    upsert_kit(&pool, &sample_kit(kit_id)).await.unwrap();

    let steps = vec![
        step(kit_id, 0, 0, 1, 1),
        step(kit_id, 1, 0, 1, 2),
        step(kit_id, 2, 0, 2, 3),
    ];
    let step_images = vec![
        step_image(kit_id, 0, "kits/9003/steps/0-aaaaaaaa.webp"),
        step_image(kit_id, 1, "kits/9003/steps/1-bbbbbbbb.webp"),
    ];

    publish_kit(&pool, kit_id, &[], &steps, &step_images, &[])
        .await
        .unwrap();

    assert!(build_data(&pool, kit_id).await.unwrap().is_none());
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn republish_returns_stale_keys(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9004_i64;
    upsert_kit(&pool, &sample_kit(kit_id)).await.unwrap();

    let steps_v1 = vec![
        step(kit_id, 0, 0, 1, 1),
        step(kit_id, 1, 0, 1, 2),
        step(kit_id, 2, 0, 2, 3),
    ];
    let images_v1 = vec![
        step_image(kit_id, 0, "A"),
        step_image(kit_id, 1, "B"),
        step_image(kit_id, 2, "C"),
    ];
    publish_kit(&pool, kit_id, &[], &steps_v1, &images_v1, &[])
        .await
        .unwrap();

    let images_v2 = vec![
        step_image(kit_id, 0, "A"),
        step_image(kit_id, 1, "B"),
        step_image(kit_id, 2, "D"),
    ];
    let stale = publish_kit(&pool, kit_id, &[], &steps_v1, &images_v2, &[])
        .await
        .unwrap();
    assert_eq!(stale, vec!["C".to_string()]);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn wrapped_parts_share_seq(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9005_i64;
    upsert_kit(&pool, &sample_kit(kit_id)).await.unwrap();

    let steps = vec![
        step(kit_id, 0, 0, 1, 3),
        step(kit_id, 0, 1, 1, 3),
        step(kit_id, 1, 0, 1, 4),
        step(kit_id, 2, 0, 2, 5),
    ];
    let step_images = vec![
        step_image(kit_id, 0, "kits/9005/steps/0-aaaaaaaa.webp"),
        step_image(kit_id, 1, "kits/9005/steps/1-bbbbbbbb.webp"),
        step_image(kit_id, 2, "kits/9005/steps/2-cccccccc.webp"),
    ];

    publish_kit(&pool, kit_id, &[], &steps, &step_images, &[])
        .await
        .unwrap();

    let built = build_data(&pool, kit_id).await.unwrap().expect("ready");
    assert_eq!(built.1.len(), 4);
    let parts: Vec<i16> = built
        .1
        .iter()
        .filter(|s| s.seq == 0)
        .map(|s| s.part)
        .collect();
    assert_eq!(parts, vec![0, 1]);
    Ok(())
}

#[sqlx::test(migrations = "./migrations")]
async fn replace_steps_unpublishes_ready_kit(pool: PgPool) -> sqlx::Result<()> {
    let kit_id = 9006_i64;
    upsert_kit(&pool, &sample_kit(kit_id)).await.unwrap();

    let steps = vec![
        step(kit_id, 0, 0, 1, 1),
        step(kit_id, 1, 0, 1, 2),
        step(kit_id, 2, 0, 2, 3),
    ];
    let step_images = vec![
        step_image(kit_id, 0, "kits/9006/steps/0-aaaaaaaa.webp"),
        step_image(kit_id, 1, "kits/9006/steps/1-bbbbbbbb.webp"),
        step_image(kit_id, 2, "kits/9006/steps/2-cccccccc.webp"),
    ];
    publish_kit(&pool, kit_id, &[], &steps, &step_images, &[])
        .await
        .unwrap();
    assert!(build_data(&pool, kit_id).await.unwrap().is_some());

    let redetected = vec![step(kit_id, 0, 0, 1, 1), step(kit_id, 1, 0, 1, 2)];
    replace_steps(&pool, kit_id, &redetected).await.unwrap();

    assert!(build_data(&pool, kit_id).await.unwrap().is_none());
    Ok(())
}