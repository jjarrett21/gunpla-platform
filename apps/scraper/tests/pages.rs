use chrono::Utc;
use gunpla_db::{get_kit, upsert_kit, Kit};
use gunpla_scraper::pages::{
    pdftoppm_page_number, render_pdf, run, validate_page_sequence, PagesOpts, repo_root,
};
use gunpla_scraper::http::Fetcher;
use sqlx::PgPool;
use std::path::PathBuf;
use std::time::Duration;

fn two_pages_pdf() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/two_pages.pdf")
}

#[test]
fn pdftoppm_page_number_parses_suffix() {
    assert_eq!(pdftoppm_page_number("p-1.png"), Some(1));
    assert_eq!(pdftoppm_page_number("p-02.png"), Some(2));
    assert_eq!(pdftoppm_page_number("1.png"), None);
}

#[test]
fn validate_page_sequence_requires_contiguous_from_one() {
    validate_page_sequence(&[1, 2, 3]).unwrap();
    assert!(validate_page_sequence(&[1, 3]).is_err());
}

#[test]
fn render_pdf_clears_stale_pdftoppm_files() {
    let pdf = two_pages_pdf();
    let temp = tempfile::tempdir().expect("tempdir");
  // Simulate an interrupted earlier render leaving a high-numbered page PNG.
    std::fs::write(temp.path().join("p-099.png"), b"stale").unwrap();
    let rendered = render_pdf(&pdf, temp.path()).expect("render");
    assert_eq!(rendered.len(), 2);
    assert_eq!(rendered[0].0, 1);
    assert_eq!(rendered[1].0, 2);
}

#[test]
fn render_pdf_two_pages() {
    let pdf = two_pages_pdf();
    let temp = tempfile::tempdir().expect("tempdir");
    let rendered = render_pdf(&pdf, temp.path()).expect("render");
    assert_eq!(rendered.len(), 2);
    for (page_no, width, height, path) in &rendered {
        assert_eq!(*page_no, path.file_stem().unwrap().to_str().unwrap().parse::<i64>().unwrap());
        assert!(path.is_file());
        assert_eq!(path.file_name().unwrap(), format!("{page_no}.png").as_str());
        assert!(*width > 0);
        assert!(*height > 0);
    }
}

#[sqlx::test(migrations = "../../crates/gunpla-db/migrations")]
async fn skips_kit_without_pdf(pool: PgPool) -> sqlx::Result<()> {
    let kit = Kit {
        id: 9999,
        name: "no pdf kit".to_string(),
        name_en: None,
        product_code: "000".to_string(),
        brand: "HG".to_string(),
        series: "機動戦士ガンダム".to_string(),
        grade: Some("HG".to_string()),
        is_gunpla: true,
        release_date: None,
        image_url: "https://example.com/x.jpg".to_string(),
        pdf_url: None,
        page_count: None,
        crawled_at: Utc::now(),
        manual_ready_at: None,
        has_manual: false,
    };
    upsert_kit(&pool, &kit).await.unwrap();

    let fetcher = Fetcher::new(Duration::from_secs(0));
    let root = repo_root();
    run(
        &pool,
        &fetcher,
        PagesOpts {
            kit_id: Some(9999),
            limit: None,
        },
        &root,
    )
    .await
    .unwrap();

    let got = get_kit(&pool, 9999).await.unwrap().expect("kit");
    assert!(got.page_count.is_none());
    Ok(())
}