//! PostgreSQL side: `PgDatabase`/`PgSession` and the SQLSTATE to `RepoError`
//! mapping. Constraint names are only mentioned here.

pub mod analytics;
pub mod broadcasts;
pub mod permissions;
pub mod products;
pub mod transactions;
pub mod users;

use deadpool_postgres::{Object, Pool, PoolError};

use crate::application::ports::db::{Conflict, Database, RepoError, Session};

#[derive(Clone)]
pub struct PgDatabase {
    pool: Pool,
}

impl PgDatabase {
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }
}

impl Database for PgDatabase {
    type Session = PgSession;

    async fn session(&self) -> Result<PgSession, RepoError> {
        Ok(PgSession {
            conn: Some(self.pool.get().await?),
            in_tx: false,
        })
    }

    async fn begin(&self) -> Result<PgSession, RepoError> {
        let conn = self.pool.get().await?;
        conn.batch_execute("BEGIN").await?;
        Ok(PgSession {
            conn: Some(conn),
            in_tx: true,
        })
    }
}

/// A pooled connection with a manual `BEGIN`/`COMMIT` (a `tokio_postgres::Transaction`
/// borrows its client, so it cannot be stored next to it). If dropped inside a
/// transaction, the connection is detached from the pool, so the server rolls
/// back and a half-open transaction is never reused.
pub struct PgSession {
    conn: Option<Object>,
    in_tx: bool,
}

impl PgSession {
    /// The connection, for the `pub(crate)` SQL functions of each feature.
    pub fn client(&self) -> &tokio_postgres::Client {
        self.conn
            .as_ref()
            .expect("connection is present until drop")
    }
}

impl Session for PgSession {
    async fn commit(mut self) -> Result<(), RepoError> {
        if self.in_tx {
            self.client().batch_execute("COMMIT").await?;
            self.in_tx = false;
        }
        Ok(())
    }
}

impl Drop for PgSession {
    fn drop(&mut self) {
        if self.in_tx
            && let Some(conn) = self.conn.take()
        {
            drop(Object::take(conn));
        }
    }
}

/// Maps a PostgreSQL SQLSTATE and the violated constraint name to an error.
/// Pure, so the mapping can be tested without a database.
pub(crate) fn map_sql_state(code: &str, constraint: Option<&str>) -> RepoError {
    match (code, constraint) {
        ("23505", Some("users_email_key")) => RepoError::Conflict(Conflict::Email),
        ("23505", Some("users_username_key")) => RepoError::Conflict(Conflict::Username),
        ("23505", Some("products_user_name_key")) => RepoError::Conflict(Conflict::ProductName),
        ("23505", Some("transactions_client_uuid_key")) => {
            RepoError::Conflict(Conflict::ClientUuid)
        }
        ("23505", _) => RepoError::Conflict(Conflict::Other),
        ("23514", Some("products_stock_nonneg")) => RepoError::StockNegative,
        ("23514", _) => RepoError::Invalid,
        ("23503", _) => RepoError::AccountGone,
        _ => {
            tracing::error!(sqlstate = code, constraint, "unmapped database error");
            RepoError::Other(format!("SQLSTATE {code}"))
        }
    }
}

impl From<tokio_postgres::Error> for RepoError {
    fn from(err: tokio_postgres::Error) -> Self {
        match err.code() {
            Some(state) => {
                let constraint = err.as_db_error().and_then(|db| db.constraint());
                map_sql_state(state.code(), constraint)
            }
            None if err.is_closed() => {
                tracing::warn!(error = %err, "database connection closed");
                RepoError::Unavailable
            }
            None => {
                tracing::error!(error = %err, "database call failed without an SQLSTATE");
                RepoError::Other(err.to_string())
            }
        }
    }
}

impl From<PoolError> for RepoError {
    fn from(err: PoolError) -> Self {
        tracing::warn!(error = %err, "could not get a database connection");
        RepoError::Unavailable
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlstates_map_to_repo_errors() {
        let cases = [
            (
                "23505",
                Some("users_email_key"),
                RepoError::Conflict(Conflict::Email),
            ),
            (
                "23505",
                Some("users_username_key"),
                RepoError::Conflict(Conflict::Username),
            ),
            (
                "23505",
                Some("products_user_name_key"),
                RepoError::Conflict(Conflict::ProductName),
            ),
            (
                "23505",
                Some("transactions_client_uuid_key"),
                RepoError::Conflict(Conflict::ClientUuid),
            ),
            (
                "23505",
                Some("some_unknown_key"),
                RepoError::Conflict(Conflict::Other),
            ),
            ("23505", None, RepoError::Conflict(Conflict::Other)),
            (
                "23514",
                Some("products_stock_nonneg"),
                RepoError::StockNegative,
            ),
            ("23514", Some("products_price_nonneg"), RepoError::Invalid),
            (
                "23503",
                Some("products_user_id_fkey"),
                RepoError::AccountGone,
            ),
        ];
        for (code, constraint, expected) in cases {
            assert_eq!(
                map_sql_state(code, constraint),
                expected,
                "{code} {constraint:?}"
            );
        }
        assert!(matches!(map_sql_state("42P01", None), RepoError::Other(_)));
    }
}
