use crate::parse::{is_gunpla, parse_detail, parse_grade_full, parse_index};
use anyhow::Context;
use chrono::Utc;
use gunpla_db::{kit_exists, upsert_kit, Kit};
use sqlx::PgPool;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct CrawlOpts {
    pub limit: Option<u64>,
    pub refresh: bool,
    pub start_page: u32,
}

pub trait PageSource: Send + Sync {
    fn index(
        &self,
        page: u32,
    ) -> impl std::future::Future<Output = anyhow::Result<String>> + Send;
    fn detail(
        &self,
        id: i64,
    ) -> impl std::future::Future<Output = anyhow::Result<String>> + Send;
}

pub async fn run<S: PageSource>(src: &S, pool: &PgPool, opts: CrawlOpts) -> anyhow::Result<()> {
    let mut seen_this_run: HashSet<i64> = HashSet::new();
    let mut new_kits_upserted = 0u64;
    let mut page = opts.start_page;

    loop {
        if opts
            .limit
            .is_some_and(|limit| new_kits_upserted >= limit)
        {
            break;
        }

        let html = src.index(page).await.context("fetch index page")?;
        let items = parse_index(&html);

        if items.is_empty() {
            eprintln!("index page {page} returned zero items; stopping crawl");
            break;
        }

        if items.iter().all(|i| seen_this_run.contains(&i.id)) {
            break;
        }

        let mut limit_reached = false;
        for item in items {
            seen_this_run.insert(item.id);

            if opts
                .limit
                .is_some_and(|limit| new_kits_upserted >= limit)
            {
                limit_reached = true;
                break;
            }

            let exists = kit_exists(pool, item.id).await?;
            if exists && !opts.refresh {
                continue;
            }

            // one bad detail page must not abort a multi-hour crawl; it's retried on the next run
            let detail = match src.detail(item.id).await.and_then(|h| parse_detail(item.id, &h)) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("skipped kit {}: {e:#}", item.id);
                    continue;
                }
            };
            let grade = parse_grade_full(&detail.brand, &detail.name, item.name_en.as_deref());
            let gunpla = is_gunpla(&detail.series);

            let kit = Kit {
                id: detail.id,
                name: detail.name,
                name_en: item.name_en,
                product_code: detail.product_code,
                brand: detail.brand,
                series: detail.series,
                grade,
                is_gunpla: gunpla,
                release_date: detail.release_date,
                image_url: detail.image_url,
                pdf_url: detail.pdf_url,
                page_count: None,
                crawled_at: Utc::now(),
                manual_ready_at: None,
                has_manual: false,
                step_count: 0,
            };

            upsert_kit(pool, &kit).await?;
            if !exists {
                new_kits_upserted += 1;
            }
            println!("crawled kit {} {} ({})", kit.id, kit.name, kit.brand);
        }

        if limit_reached
            || opts
                .limit
                .is_some_and(|limit| new_kits_upserted >= limit)
        {
            break;
        }

        page += 1;
    }

    Ok(())
}