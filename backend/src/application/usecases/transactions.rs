//! Transaction use cases: the day list, detail and void.

use thiserror::Error;
use time::{Date, OffsetDateTime};

use crate::application::context::{Ctx, Forbidden};
use crate::application::ports::clock::Clock;
use crate::application::ports::db::{Database, RepoError, Session};
use crate::application::ports::transactions::TransactionRepo;
use crate::domain::auth::Perm;
use crate::domain::shared::time::{parse_day, wib_date};
use crate::domain::shared::validation::Validation;
use crate::domain::transactions::{DaySummary, Transaction, TransactionListItem, void_reason};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TransactionError {
    #[error("invalid {}", .0.field)]
    Invalid(Validation),
    /// `date` is not `YYYY-MM-DD`.
    #[error("invalid date")]
    InvalidDate,
    /// The cursor could not be decoded (by the caller-supplied decoder).
    #[error("invalid cursor")]
    InvalidCursor,
    /// The request body could not be read; the text says why.
    #[error("invalid body: {0}")]
    InvalidBody(String),
    #[error("forbidden")]
    Forbidden,
    #[error("transaction not found")]
    NotFound,
    #[error("transaction already voided")]
    AlreadyVoided,
    #[error(transparent)]
    Repo(#[from] RepoError),
}

impl From<Forbidden> for TransactionError {
    fn from(_: Forbidden) -> Self {
        TransactionError::Forbidden
    }
}

impl From<Validation> for TransactionError {
    fn from(v: Validation) -> Self {
        TransactionError::Invalid(v)
    }
}

/// One page of a day (`limit + 1` rows) and, on the first page, the day's totals.
pub struct DayList {
    pub rows: Vec<TransactionListItem>,
    pub day: Option<DaySummary>,
}

/// The user's transactions on `date` (default: today, WIB). `decode` turns the
/// raw cursor into `(occurred_at, id)`; the date and cursor are parsed after the
/// permission check, the date first.
pub async fn list<D>(
    db: &D,
    clock: &impl Clock,
    ctx: &Ctx,
    date: Option<&str>,
    cursor: Option<&str>,
    decode: impl FnOnce(&str) -> Result<(OffsetDateTime, i64), TransactionError>,
    limit: i64,
) -> Result<DayList, TransactionError>
where
    D: Database,
    D::Session: TransactionRepo,
{
    ctx.require(Perm::TransactionRead)?;
    let date: Date = match date {
        Some(s) => parse_day(s).ok_or(TransactionError::InvalidDate)?,
        None => wib_date(clock.now()),
    };
    let before = cursor.map(decode).transpose()?;
    let user = ctx.actor.id;
    let mut s = db.session().await?;
    let rows = s.list_day(user, date, before, limit + 1).await?;
    let day = match before {
        None => Some(s.day_summary(user, date).await?),
        Some(_) => None,
    };
    Ok(DayList { rows, day })
}

pub async fn detail<D>(db: &D, ctx: &Ctx, id: i64) -> Result<Transaction, TransactionError>
where
    D: Database,
    D::Session: TransactionRepo,
{
    ctx.require(Perm::TransactionRead)?;
    let found = db.session().await?.find(ctx.actor.id, id).await?;
    found.ok_or(TransactionError::NotFound)
}

/// Voids a completed transaction (the database restores stock) and returns it.
/// `read` gets the optional reason out of the request body, after the permission check.
pub async fn void<D>(
    db: &D,
    ctx: &Ctx,
    id: i64,
    read: impl FnOnce() -> Result<Option<String>, TransactionError>,
) -> Result<Transaction, TransactionError>
where
    D: Database,
    D::Session: TransactionRepo,
{
    ctx.require(Perm::TransactionVoid)?;
    let reason = void_reason(read()?.as_deref())?;
    let user = ctx.actor.id;
    let mut s = db.begin().await?;
    let voided = s.void(user, id, reason.as_deref()).await?;
    let found = s.find(user, id).await?;
    match found {
        None => Err(TransactionError::NotFound),
        Some(_) if !voided => Err(TransactionError::AlreadyVoided),
        Some(t) => {
            s.commit().await?;
            Ok(t)
        }
    }
}
