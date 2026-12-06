use anyhow::{Context, Result};
use scraper::{Html, Selector};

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

            let mut full_name = name_el.text().collect::<String>();
            if let Some(ref en) = name_en {
                if let Some(pos) = full_name.find(en.as_str()) {
                    full_name.replace_range(pos..pos + en.len(), "");
                }
            }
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
    let dt_sel = Selector::parse("dt.bl_detail_box_title").unwrap();
    let dd_sel = Selector::parse("dd.bl_detail_box_txt").unwrap();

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

    let product_code = product_code.context("missing product code")?;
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

fn extract_pdf_url(document: &Html, id: i64) -> Option<String> {
    let manual_sel = Selector::parse("a[data-src]").unwrap();
    let needle = format!("file=/pdf/{id}.pdf");
    for anchor in document.select(&manual_sel) {
        if let Some(data_src) = anchor.value().attr("data-src") {
            if data_src.contains(&needle) {
                return Some(format!("https://manual.bandai-hobby.net/pdf/{id}.pdf"));
            }
        }
    }
    None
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
    let (month, day) = if let Some((m, d)) = rest.split_once('月') {
        let month = m.trim();
        let day = d.strip_suffix('日').unwrap_or(d).trim();
        (month, day)
    } else {
        return None;
    };
    if !month.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let month = format!("{month:0>2}");
    if day.is_empty() {
        return Some(format!("{year}-{month}"));
    }
    if !day.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("{year}-{month}-{day:0>2}"))
}

pub fn parse_grade(brand: &str, name: &str) -> Option<String> {
    for grade in GRADES {
        if brand == *grade {
            return Some((*grade).to_string());
        }
    }
    for grade in GRADES {
        if name_starts_with_grade(name, grade) {
            return Some((*grade).to_string());
        }
    }
    None
}

fn name_starts_with_grade(name: &str, grade: &str) -> bool {
    if !name.starts_with(grade) {
        return false;
    }
    let rest = &name[grade.len()..];
    rest.is_empty() || rest.starts_with(' ') || rest.starts_with('/')
}

pub fn is_gunpla(series: &str) -> bool {
    let lower = series.to_ascii_lowercase();
    series.contains("ガンダム") || lower.contains("gundam")
}