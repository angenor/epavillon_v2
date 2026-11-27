//! Ce dont les routes du module ont besoin, et rien de plus.

use kernel::config::Config;
use kernel::db::Db;
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AnalyticsState {
    db: Db,
    config: Arc<Config>,
    visitor_secret: Arc<String>,
}

impl AnalyticsState {
    pub fn new(db: Db, config: Arc<Config>) -> Self {
        let visitor_secret = match &config.analytics.visitor_secret {
            Some(secret) => secret.expose().to_owned(),
            None => {
                tracing::warn!("ANALYTICS_VISITOR_SECRET absent : secret tiré au démarrage, un redémarrage recompte les visiteurs du jour");
                let mut octets = [0u8; 32];
                rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut octets);
                octets.iter().map(|o| format!("{o:02x}")).collect()
            }
        };
        Self {
            db,
            config,
            visitor_secret: Arc::new(visitor_secret),
        }
    }

    pub fn visitor_secret(&self) -> &str {
        &self.visitor_secret
    }

    pub fn db(&self) -> &Db {
        &self.db
    }

    pub fn pool(&self) -> &PgPool {
        self.db.pool()
    }

    pub fn config(&self) -> &Config {
        &self.config
    }
}
