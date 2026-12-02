use std::sync::Arc;

use sqlx::postgres::PgPoolOptions;
use task_api::{
    build_router,
    cache::{Cache, InMemoryCache, RedisCache},
    config::Config,
    email::DevEmailSender,
    AppState,
};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,task_api=debug,tower_http=info")),
        )
        .init();

    let config = Config::from_env()?;

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    tracing::info!("database migrations applied");

    let cache: Arc<dyn Cache> = match &config.redis_url {
        Some(url) => {
            tracing::info!("using Redis cache");
            Arc::new(RedisCache::connect(url).await?)
        }
        None => {
            tracing::warn!("REDIS_URL not set: using in-memory cache (single instance only)");
            Arc::new(InMemoryCache::new())
        }
    };

    if config.dev_endpoints_enabled {
        tracing::warn!("development endpoints enabled (/seed/*, /dev/*)");
    }

    let bind_addr = config.bind_addr.clone();
    let email = Arc::new(DevEmailSender::new(pool.clone()));
    let state = AppState::new(pool, cache, email, config);

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!("listening on http://{}", listener.local_addr()?);
    axum::serve(listener, build_router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down");
}
