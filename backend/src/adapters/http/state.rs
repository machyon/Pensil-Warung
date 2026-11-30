//! Shared application state, cloned into every handler.

use std::sync::Arc;

use deadpool_postgres::Pool;

use crate::adapters::pg::PgDatabase;
use crate::infrastructure::clock::SystemClock;
use crate::infrastructure::google::GoogleKeys;
use crate::infrastructure::image::ImageProcessor;
use crate::infrastructure::jwt::Jwt;

use crate::auth::perms::Permissions;
use crate::config::Config;
use crate::storage::Storage;

#[derive(Clone)]
pub struct AppState {
    /// Raw pool, until the unmoved modules use `db`.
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
}
