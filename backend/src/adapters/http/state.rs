//! Shared application state, cloned into every handler.

use std::sync::Arc;

use deadpool_postgres::Pool;

use crate::adapters::pg::PgDatabase;
use crate::infrastructure::clock::SystemClock;
use crate::infrastructure::google::{GoogleJwks, GoogleKeys};
use crate::infrastructure::image::ImageProcessor;
use crate::infrastructure::jwt::Jwt;
use crate::infrastructure::password::Argon2Hasher;

use crate::application::ports::storage::Storage;
use crate::domain::auth::Permissions;
use crate::infrastructure::config::Config;

#[derive(Clone)]
pub struct AppState {
    /// Raw pool, for the readiness check (`/health/db`).
    pub pool: Pool,
    pub db: PgDatabase,
    pub clock: SystemClock,
    pub config: Arc<Config>,
    /// Role permissions, loaded once at startup (`Permissions::load`).
    pub perms: Arc<Permissions>,
    /// Cached Google signing keys for `POST /auth/google`.
    pub google_keys: Arc<GoogleKeys>,
    /// Photo storage. `None` when Tigris is not configured.
    pub storage: Option<Arc<dyn Storage>>,
    pub photos: ImageProcessor,
}

impl AppState {
    /// The token issuer, with the secret and lifetime from config.
    pub fn tokens(&self) -> Jwt<'_> {
        Jwt {
            secret: &self.config.jwt_secret,
            expires_in: self.config.jwt_expires_in,
        }
    }

    pub fn hasher(&self) -> Argon2Hasher {
        Argon2Hasher
    }

    /// The Google verifier, with the JWKS URL and client ids from config.
    pub fn google(&self) -> GoogleJwks<'_> {
        GoogleJwks {
            keys: &self.google_keys,
            jwks_url: &self.config.google_jwks_url,
            client_ids: &self.config.google_client_ids,
        }
    }

    /// State for unit tests; the pool connects lazily.
    #[cfg(test)]
    pub(crate) fn for_tests(database_url: &str) -> Self {
        let config = Config::from_lookup(|key| match key {
            "DATABASE_URL" => Some(database_url.to_owned()),
            _ => None,
        })
        .expect("config");
        let pool = crate::infrastructure::db::create_pool(&config).expect("pool");
        AppState {
            db: PgDatabase::new(pool.clone()),
            clock: SystemClock,
            pool,
            config: Arc::new(config),
            perms: Arc::default(),
            google_keys: Arc::default(),
            storage: None,
            photos: ImageProcessor,
        }
    }
}
