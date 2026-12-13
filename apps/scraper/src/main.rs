use clap::{Parser, Subcommand};
use gunpla_scraper::crawl::{self, CrawlOpts};
use gunpla_scraper::grades;
use gunpla_scraper::http;
use gunpla_scraper::names::{self, NamesOpts};
use gunpla_scraper::pages::{self, PagesOpts};
use gunpla_scraper::pending;
use gunpla_scraper::publish;
use gunpla_scraper::steps::{self, Detector, StepsOpts};
use gunpla_db::connect;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "gunpla-scraper")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Crawl {
        #[arg(long)]
        limit: Option<u64>,
        #[arg(long)]
        refresh: bool,
        #[arg(long, default_value = "1")]
        start_page: u32,
    },
    Pages {
        #[arg(long, conflicts_with = "limit")]
        kit: Option<i64>,
        #[arg(long, conflicts_with = "kit")]
        limit: Option<i64>,
    },
    Steps {
        #[arg(long, conflicts_with = "limit")]
        kit: Option<i64>,
        #[arg(long, conflicts_with = "kit")]
        limit: Option<i64>,
        #[arg(long, value_enum, default_value_t = Detector::Cv)]
        detector: Detector,
    },
    Names {
        #[arg(long, default_value = "100")]
        batch: usize,
        #[arg(long)]
        limit: Option<i64>,
    },
    Publish {
        #[arg(long)]
        kit: i64,
    },
    Pending {
        #[arg(long)]
        limit: Option<i64>,
    },
    BackfillGrades,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    if let Commands::Pending { limit } = cli.command {
        let limit = limit.unwrap_or(i64::MAX);
        return pending::run(limit).await;
    }

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://localhost/gunpla".to_string());
    let repo_root = pages::repo_root();
    if let Commands::Publish { kit } = cli.command {
        return publish::run(&database_url, &repo_root, kit).await;
    }

    let pool = connect(&database_url).await?;

    match cli.command {
        Commands::Pending { .. } | Commands::Publish { .. } => unreachable!(),
        Commands::Crawl {
            limit,
            refresh,
            start_page,
        } => {
            let fetcher = http::Fetcher::new(Duration::from_secs(1));
            crawl::run(
                &fetcher,
                &pool,
                CrawlOpts {
                    limit,
                    refresh,
                    start_page,
                },
            )
            .await?;
        }
        Commands::Pages { kit, limit } => {
            if kit.is_none() && limit.is_none() {
                anyhow::bail!("pages requires --kit ID or --limit N");
            }
            let fetcher = http::Fetcher::new(Duration::from_secs(1));
            pages::run(
                &pool,
                &fetcher,
                PagesOpts { kit_id: kit, limit },
                &repo_root,
            )
            .await?;
        }
        Commands::Steps {
            kit,
            limit,
            detector,
        } => {
            if kit.is_none() && limit.is_none() {
                anyhow::bail!("steps requires --kit ID or --limit N");
            }
            steps::run(
                &pool,
                StepsOpts {
                    kit_id: kit,
                    limit,
                    detector,
                },
                &repo_root,
            )
            .await?;
        }
        Commands::Names { batch, limit } => {
            names::run(
                &pool,
                NamesOpts {
                    batch,
                    limit,
                },
            )
            .await?;
        }
        Commands::BackfillGrades => {
            grades::backfill_null_grades(&pool).await?;
        }
    }

    Ok(())
}