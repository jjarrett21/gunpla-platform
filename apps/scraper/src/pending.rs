use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

pub fn catalog_database_url_from(
    publish: Option<&str>,
    database: Option<&str>,
) -> anyhow::Result<String> {
    publish
        .map(|s| s.to_string())
        .or_else(|| database.map(|s| s.to_string()))
        .context("DATABASE_URL")
}

pub fn catalog_database_url() -> anyhow::Result<String> {
    catalog_database_url_from(
        std::env::var("PUBLISH_DATABASE_URL").ok().as_deref(),
        std::env::var("DATABASE_URL").ok().as_deref(),
    )
}

pub async fn pending_kit_ids(pool: &PgPool, limit: i64) -> anyhow::Result<Vec<i64>> {
    let kits = gunpla_db::kits_without_manual(pool, limit).await?;
    Ok(kits.into_iter().map(|k| k.id).collect())
}

pub async fn connect_query_only(url: &str) -> anyhow::Result<PgPool> {
    PgPoolOptions::new()
        .max_connections(1)
        .connect(url)
        .await
        .context("connect to database")
}

pub async fn run(limit: i64) -> anyhow::Result<()> {
    let url = catalog_database_url()?;
    let pool = connect_query_only(&url).await?;
    let ids = pending_kit_ids(&pool, limit).await?;
    for id in ids {
        println!("{id}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_database_url_prefers_publish() {
        assert_eq!(
            catalog_database_url_from(Some("postgres://publish"), Some("postgres://local")).unwrap(),
            "postgres://publish"
        );
        assert_eq!(
            catalog_database_url_from(None, Some("postgres://local")).unwrap(),
            "postgres://local"
        );
        assert!(catalog_database_url_from(None, None).is_err());
    }
}