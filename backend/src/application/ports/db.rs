//! Database port: sessions (optionally inside a transaction) and the errors
//! repositories report. Feature repos are traits implemented by the session.

use std::future::Future;

use thiserror::Error;

pub trait Database: Clone + Send + Sync + 'static {
    type Session: Session;
    /// Autocommit session (reads, single writes).
    fn session(&self) -> impl Future<Output = Result<Self::Session, RepoError>> + Send;
    /// Session inside BEGIN ... COMMIT. Dropped without `commit()` = rolled back.
    fn begin(&self) -> impl Future<Output = Result<Self::Session, RepoError>> + Send;
}

pub trait Session: Send {
    /// Commits the transaction. A no-op for a `session()`.
    fn commit(self) -> impl Future<Output = Result<(), RepoError>> + Send;
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RepoError {
    #[error("database unavailable")]
    Unavailable,
    /// A foreign key to `users` failed: the account no longer exists.
    #[error("account gone")]
    AccountGone,
    #[error("conflict: {0:?}")]
    Conflict(Conflict),
    #[error("stock would go below zero")]
    StockNegative,
    /// A CHECK constraint other than the stock one.
    #[error("check constraint violated")]
    Invalid,
    #[error("database error: {0}")]
    Other(String),
}

/// A unique constraint that was violated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    Email,
    Username,
    ProductName,
    ClientUuid,
    /// Any other unique index.
    Other,
}
