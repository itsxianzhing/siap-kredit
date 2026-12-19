use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

/// Connects to Postgres (retrying briefly, so it is safe right after `docker compose up -d`).
pub async fn connect(database_url: &str) -> anyhow::Result<PgPool> {
    let mut last_error = None;
    for attempt in 1..=10 {
        match PgPoolOptions::new()
            .max_connections(10)
            .connect(database_url)
            .await
        {
            Ok(pool) => return Ok(pool),
            Err(err) => {
                tracing::warn!("database not ready (attempt {attempt}/10): {err}");
                last_error = Some(err);
                tokio::time::sleep(std::time::Duration::from_millis(750)).await;
            }
        }
    }
    Err(anyhow::anyhow!("could not connect to database: {:?}", last_error))
}

/// Runs pending SQL migrations (embedded at compile time from `backend/migrations`).
pub async fn migrate(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .context("failed to run database migrations")?;
    Ok(())
}
