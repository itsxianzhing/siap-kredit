use std::net::SocketAddr;

use siapkredit::config::Config;
use siapkredit::routes::{self, AppState};
use siapkredit::{db, llm};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "siapkredit=info,tower_http=warn".into()),
        )
        .init();

    let config = Config::from_env();
    let pool = db::connect(&config.database_url).await?;
    db::migrate(&pool).await?;
    tokio::fs::create_dir_all(&config.upload_dir).await?;

    // Missing or invalid LLM settings never stop the server: live mode simply
    // falls back to the scripted content for every LLM call.
    let llm_client = match llm::build_client(&config) {
        Ok(client) => Some(client),
        Err(err) => {
            tracing::warn!("LLM not configured ({err:#}); scripted fallbacks will be used when needed");
            None
        }
    };

    let state = AppState {
        pool,
        config: config.clone(),
        llm: llm_client,
    };
    let app = routes::build_router(state, &config);

    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(
        "SiapKredit server listening on http://localhost:{} (DEMO_MODE={})",
        config.port,
        config.demo_mode.as_str()
    );
    axum::serve(listener, app).await?;
    Ok(())
}
