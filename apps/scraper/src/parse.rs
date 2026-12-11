use anyhow::{Context, Result};
use scraper::{Html, Selector};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexItem {
    pub id: i64,
    pub name: String,
    pub name_en: Option<String>,
    pub image_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detail {
    pub id: i64,
    pub name: String,
    pub product_code: String,
    pub release_date: Option<String>,
    pub brand: String,
    pub series: String,
    pub image_url: String,
    pub pdf_url: Option<String>,
}

const GRADES: &[&str] = &[
    "PG", "MGEX", "MGSD", "MG", "RG", "HG", "EG", "SD", "FM", "RE/100", "HiRM",
];

pub fn parse_index(html: &str) -> Vec<IndexItem> {
    let document = Html::parse_document(html);
    let item_sel = Selector::parse("div.bl_result_item > a[href^=\"/menus/detail/\"]").unwrap();
    let name_sel = Selector::parse(".bl_result_name").unwrap();
    let name_en_sel = Selector::parse(".bl_result_name_en").unwrap();
    let img_sel = Selector::parse(".bl_result_img img[src]").unwrap();

    document
        .select(&item_sel)
        .filter_map(|anchor| {
            let href = anchor.value().attr("href")?;
            let id: i64 = href.strip_prefix("/menus/detail/")?.parse().ok()?;

            let name_el = anchor.select(&name_sel).next()?;
            let name_en = name_el
                .select(&name_en_sel)
                .next()
                .map(|span| span.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty());

            let full_name: String = name_el
                .children()
                .filter_map(|n| n.value().as_text().map(|t| t.to_string()))
                .collect();
            let name = full_name.split_whitespace().collect::<Vec<_>>().join(" ");

            let image_url = anchor
                .select(&img_sel)
                .next()?
                .value()
                .attr("src")?
                .to_string();

            Some(IndexItem {
                id,
                name,
                name_en,
                image_url,
            })
        })
        .collect()
}

pub fn parse_detail(id: i64, html: &str) -> Result<Detail> {
    let document = Html::parse_document(html);

    let title_sel = Selector::parse("h2.el_title span").unwrap();
    let name = document
        .select(&title_sel)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .filter(|s| !s.is_empty())
        .context("missing detail title")?;

    let img_sel = Selector::parse(".bl_detail_img img[src]").unwrap();
    let image_url = document
        .select(&img_sel)
        .next()
        .and_then(|el| el.value().attr("src"))
        .context("missing detail image")?
        .to_string();

    let dl_sel = Selector::parse("dl.bl_detail_box_item").unwrap();
    let dt_sel = Selector::parse("dt").unwrap();
    let dd_sel = Selector::parse("dd").unwrap();

    let mut product_code = None;
    let mut release_raw = None;
    let mut brand = None;
    let mut series = None;

    for dl in document.select(&dl_sel) {
        let dt = dl.select(&dt_sel).next();
        let dd = dl.select(&dd_sel).next();
        let (Some(dt), Some(dd)) = (dt, dd) else {
            continue;
        };
        let label = dt.text().collect::<String>().trim().to_string();
        let value = dd.text().collect::<String>().trim().to_string();
        if value.is_empty() {
            continue;
        }
        if label.starts_with("品番") {
            product_code = Some(value);
        } else if label.starts_with("発売日") {
            release_raw = Some(value);
        } else if label.starts_with("ブランド") {
            brand = Some(value);
        } else if label.starts_with("作品") {
            series = Some(value);
        }
    }

    // store-exclusive kits (e.g. ガンダムベース限定) have no 品番
    let product_code = product_code.unwrap_or_default();
    let brand = brand.context("missing brand")?;
    let series = series.context("missing series")?;
    let release_date = release_raw.and_then(|s| normalize_release(&s));

    let pdf_url = extract_pdf_url(&document, id);

    Ok(Detail {
        id,
        name,
        product_code,
        release_date,
        brand,
        series,
        image_url,
        pdf_url,
    })
}

fn extract_pdf_url(document: &Html, _id: i64) -> Option<String> {
    let manual_sel = Selector::parse("a[data-src]").unwrap();
    document.select(&manual_sel).find_map(|anchor| {
        let data_src = anchor.value().attr("data-src")?;
        let file = data_src.split(['?', '&']).find_map(|kv| kv.strip_prefix("file="))?;
        let n = file.strip_prefix("/pdf/")?.strip_suffix(".pdf")?;
        (!n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            .then(|| format!("https://manual.bandai-hobby.net/pdf/{n}.pdf"))
    })
}

pub fn normalize_release(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() || s == "未定" {
        return None;
    }
    let s = s.strip_suffix("発売").unwrap_or(s).trim();
    let parts: Vec<&str> = s.split('年').collect();
    if parts.len() != 2 {
        return None;
    }
    let year = parts[0].trim();
    if year.len() != 4 || !year.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let rest = parts[1].trim();
    let (m, d) = rest.split_once('月')?;
    let y: i32 = year.parse().ok()?;
    let m: u32 = m.trim().parse().ok()?;
    let d = d.trim();
    if d.is_empty() {
        return (1..=12).contains(&m).then(|| format!("{y}-{m:02}"));
    }
    let d: u32 = d.strip_suffix('日')?.trim().parse().ok()?;
    chrono::NaiveDate::from_ymd_opt(y, m, d).map(|dt| dt.format("%Y-%m-%d").to_string())
}

fn nfkc(s: &str) -> String {
    s.chars().nfkc().collect()
}

fn grade_from_brand(brand: &str) -> Option<String> {
    let brand = nfkc(brand);
    let upper = brand.to_ascii_uppercase();
    if upper == "HGUC" {
        return Some("HG".to_string());
    }
    if upper == "ENTRY GRADE" {
        return Some("EG".to_string());
    }
    if upper == "FULL MECHANICS" {
        return Some("FM".to_string());
    }
    if brand == "SDガンダム クロスシルエット"
        || upper == "SDBD"
        || upper == "SDEX"
        || upper == "SDCS"
    {
        return Some("SD".to_string());
    }
    for grade in GRADES {
        if brand == *grade {
            return Some((*grade).to_string());
        }
    }
    None
}

pub fn parse_grade(brand: &str, name: &str) -> Option<String> {
    let brand = nfkc(brand);
    let name = nfkc(name);

    if let Some(g) = grade_from_brand(&brand) {
        return Some(g);
    }
    for grade in GRADES {
        if name_starts_with_grade(&name, grade) {
            return Some((*grade).to_string());
        }
    }
    None
}

pub fn parse_grade_full(brand: &str, name: &str, name_en: Option<&str>) -> Option<String> {
    if let Some(g) = parse_grade(brand, name) {
        return Some(g);
    }
    name_en.and_then(crate::grades::grade_from_name_en)
}

fn name_starts_with_grade(name: &str, grade: &str) -> bool {
    if !name.starts_with(grade) {
        return false;
    }
    let rest = &name[grade.len()..];
    rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with('/')
}

pub fn is_gunpla(series: &str) -> bool {
    let lower = series.to_ascii_lowercase();
    series.contains("ガンダム") || lower.contains("gundam")
}

#[cfg(test)]
mod grade_full_tests {
    use super::parse_grade_full;

    #[test]
    fn grade_from_en_hg_variants() {
        for prefix in ["HG", "HGUC", "HGBF", "HGCE", "HGAC", "HGBD", "HGIBO"] {
            let name = format!("{prefix} 1/144 Example");
            assert_eq!(
                parse_grade_full("その他", "no grade", Some(&name)).as_deref(),
                Some("HG"),
                "{prefix}"
            );
        }
    }

    #[test]
    fn grade_from_en_fixed_grades() {
        assert_eq!(
            parse_grade_full("その他", "x", Some("RG 1/144 Nu")).as_deref(),
            Some("RG")
        );
        assert_eq!(
            parse_grade_full("その他", "x", Some("MG 1/100 Wing")).as_deref(),
            Some("MG")
        );
        assert_eq!(
            parse_grade_full("その他", "x", Some("PG 1/60 Unicorn")).as_deref(),
            Some("PG")
        );
        assert_eq!(
            parse_grade_full("その他", "x", Some("RE/100 MK-III")).as_deref(),
            Some("RE/100")
        );
        assert_eq!(
            parse_grade_full("その他", "x", Some("MGSD Freedom")).as_deref(),
            Some("MGSD")
        );
        assert_eq!(
            parse_grade_full("その他", "x", Some("MGEX Unicorn")).as_deref(),
            Some("MGEX")
        );
        assert_eq!(
            parse_grade_full("その他", "x", Some("SD Gundam")).as_deref(),
            Some("SD")
        );
        assert_eq!(
            parse_grade_full("その他", "x", Some("BB SENSHI Knight")).as_deref(),
            Some("SD")
        );
        assert_eq!(
            parse_grade_full("その他", "x", Some("ENTRY GRADE Strike")).as_deref(),
            Some("EG")
        );
        assert_eq!(
            parse_grade_full("その他", "x", Some("FULL MECHANICS Barbatos")).as_deref(),
            Some("FM")
        );
    }

    #[test]
    fn grade_from_en_none_and_hguc_example() {
        assert_eq!(
            parse_grade_full(
                "その他",
                "armor",
                Some("30MM 1/144 OPTION ARMOR")
            ),
            None
        );
        assert_eq!(
            parse_grade_full(
                "その他",
                "gelgoog",
                Some("HGUC 1/144 GELGOOG")
            )
            .as_deref(),
            Some("HG")
        );
    }

    #[test]
    fn parse_grade_full_prefers_brand_name_over_name_en() {
        assert_eq!(
            parse_grade_full("MG", "MG kit", Some("HG 1/144 Other")).as_deref(),
            Some("MG")
        );
    }

    #[test]
    fn grade_from_en_extra_aliases() {
        assert_eq!(
            parse_grade_full("その他", "x", Some("SDBF STAR WINNING GUNDAM")).as_deref(),
            Some("SD")
        );
        assert_eq!(
            parse_grade_full(
                "その他",
                "x",
                Some("BB THE GUNDAM BASE LIMITED GUNDAM")
            )
            .as_deref(),
            Some("SD")
        );
        assert_eq!(
            parse_grade_full(
                "その他",
                "x",
                Some("HI-RESOLUTION MODEL WING GUNDAM ZERO EW")
            )
            .as_deref(),
            Some("HiRM")
        );
        assert_eq!(parse_grade_full("その他", "x", Some("SDBFX DISPLAY STAND")), None);
        assert_eq!(
            parse_grade_full("その他", "x", Some("HI-RESOLUTION MODELLING TOOLS")),
            None
        );
    }
}