use gunpla_scraper::parse::{
    is_gunpla, normalize_release, parse_detail, parse_grade, parse_index,
};
use std::fs;
use std::path::PathBuf;

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    fs::read_to_string(path).expect("read fixture")
}

#[test]
fn index_has_20_items() {
    let html = fixture("index_page1.html");
    let items = parse_index(&html);
    assert_eq!(items.len(), 20);
    let first = &items[0];
    assert_eq!(first.id, 5751);
    assert_eq!(
        first.name,
        "30MM 1/144 エグザビースト（イクスワイルド）"
    );
    assert_eq!(
        first.name_en.as_deref(),
        Some("30MM 1/144 Extended Armament Beast (EXWILD)")
    );
    assert_eq!(
        first.image_url,
        "https://bandai-hobby.net/images/2845060.jpg"
    );
}

#[test]
fn detail_mg_zaku() {
    let html = fixture("detail_5545_mg_zaku.html");
    let detail = parse_detail(5545, &html).expect("parse detail");
    assert!(detail.name.starts_with("MG 1/100 ブレイズザクファントム"));
    assert_eq!(detail.product_code, "2815193");
    assert_eq!(detail.release_date.as_deref(), Some("2026-09"));
    assert_eq!(detail.brand, "MG");
    assert_eq!(detail.series, "機動戦士ガンダムSEED DESTINY");
    assert_eq!(
        detail.pdf_url.as_deref(),
        Some("https://manual.bandai-hobby.net/pdf/5545.pdf")
    );
    assert!(is_gunpla(&detail.series));
    assert_eq!(parse_grade(&detail.brand, &detail.name), Some("MG".to_string()));
}

#[test]
fn detail_keroro_not_gunpla() {
    let html = fixture("detail_5019_keroro.html");
    let detail = parse_detail(5019, &html).expect("parse detail");
    assert_eq!(detail.release_date.as_deref(), Some("2026-10-31"));
    assert_eq!(detail.brand, "HG");
    assert_eq!(detail.series, "その他");
    assert!(!is_gunpla(&detail.series));
}

#[test]
fn detail_without_pdf() {
    let html = fixture("detail_5545_mg_zaku.html").replace("file=/pdf/5545.pdf", "");
    let detail = parse_detail(5545, &html).expect("parse detail");
    assert!(detail.pdf_url.is_none());
}

#[test]
fn normalize_release_cases() {
    assert_eq!(
        normalize_release("2026年10月31日発売").as_deref(),
        Some("2026-10-31")
    );
    assert_eq!(
        normalize_release("2026年9月発売").as_deref(),
        Some("2026-09")
    );
    assert_eq!(normalize_release(""), None);
    assert_eq!(normalize_release("未定"), None);
}
#[test]
fn review_regressions() {
    use gunpla_scraper::parse::*;
    assert_eq!(normalize_release("2026年 月発売"), None);
    assert_eq!(normalize_release("2026年2月30日発売"), None);
    assert_eq!(normalize_release("2026年13月発売"), None);
    assert_eq!(parse_grade("その他", "HG　ガンダム"), Some("HG".into()));
    let html = include_str!("fixtures/detail_5545_mg_zaku.html").replace("file=/pdf/5545.pdf", "file=/pdf/1234.pdf");
    assert_eq!(parse_detail(5545, &html).unwrap().pdf_url.as_deref(), Some("https://manual.bandai-hobby.net/pdf/1234.pdf"));
    let html = include_str!("fixtures/detail_5545_mg_zaku.html").replace("file=/pdf/5545.pdf", "file=/pdf/5545.pdf.bak");
    assert_eq!(parse_detail(5545, &html).unwrap().pdf_url, None);
}

#[test]
fn detail_without_product_code_is_kept() {
    let html = include_str!("fixtures/detail_5545_mg_zaku.html").replace("品番", "XX");
    assert_eq!(gunpla_scraper::parse::parse_detail(5545, &html).unwrap().product_code, "");
}

#[test]
fn parse_grade_brand_mappings_and_nfkc() {
    assert_eq!(parse_grade("HGUC", "anything"), Some("HG".to_string()));
    assert_eq!(
        parse_grade("ENTRY GRADE", "Foo"),
        Some("EG".to_string())
    );
    assert_eq!(
        parse_grade("FULL MECHANICS", "Foo"),
        Some("FM".to_string())
    );
    assert_eq!(
        parse_grade("SDガンダム クロスシルエット", "Foo"),
        Some("SD".to_string())
    );
    assert_eq!(parse_grade("SDBD", "Foo"), Some("SD".to_string()));
    assert_eq!(parse_grade("SDEX", "Foo"), Some("SD".to_string()));
    assert_eq!(parse_grade("SDCS", "Foo"), Some("SD".to_string()));
    assert_eq!(
        parse_grade("HG", "ＨＧ 1/144 ガンダム"),
        Some("HG".to_string())
    );
}
