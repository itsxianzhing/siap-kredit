use siapkredit::config::Config;
use siapkredit::{db, seed};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "siapkredit=info".into()))
        .init();

    let config = Config::from_env();
    let pool = db::connect(&config.database_url).await?;
    db::migrate(&pool).await?;
    seed::reset_and_seed(&pool).await?;

    println!("Seed selesai. Data demo siap:");
    println!("  1. Bu Rina  - Dapur Bu Rina (draft, chat kosong, belum ada transaksi)");
    println!("  2. Pak Dedi - Toko Kelontong Pak Dedi (submitted, skor kuat)");
    println!("  3. Ibu Sari - Sari Collection (submitted, skor rendah + anomali)");
    Ok(())
}
