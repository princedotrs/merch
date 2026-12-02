use std::sync::Arc;

use sqlx::PgPool;

use crate::{cache::Cache, config::Config, email::EmailSender};

/// Shared application state, cheap to clone (everything is behind `Arc`/pool handles).
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cache: Arc<dyn Cache>,
    pub email: Arc<dyn EmailSender>,
    pub config: Arc<Config>,
}

impl AppState {
    pub fn new(
        pool: PgPool,
        cache: Arc<dyn Cache>,
        email: Arc<dyn EmailSender>,
        config: Config,
    ) -> Self {
        Self {
            pool,
            cache,
            email,
            config: Arc::new(config),
        }
    }
}
