//! Transaction use cases: the day list, detail, void and revise.

use thiserror::Error;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::application::context::{Ctx, Forbidden};
use crate::application::ports::clock::Clock;
use crate::application::ports::db::{Database, RepoError, Session};
use crate::application::ports::products::ProductRepo;
use crate::application::ports::transactions::TransactionRepo;
use crate::domain::auth::Perm;
use crate::domain::shared::time::{parse_day, wib_date};
use crate::domain::shared::validation::Validation;
use crate::domain::transactions::{
    DaySummary, LineIssue, LineProblem, ReviseInvalid, ReviseLine, ReviseRefused, ReviseShape,
    Transaction, TransactionListItem, TransactionStatus, plan_revision, revise_product_ids,
    revise_shape, void_reason,
};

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
    #[error("malformed revision")]
    ReviseShape(ReviseShape),
    #[error("revision lines invalid")]
    LinesInvalid(ReviseInvalid),
    #[error("revision changes nothing")]
    NoChanges,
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

/// Revises the user's transaction `id`: voids it and stores the replacement
/// (same `occurred_at`) in one DB transaction. Returns whether a new row was
/// created (`false` is a retry that replays the stored one).
pub async fn revise<D>(
    db: &D,
    ctx: &Ctx,
    id: i64,
    client_uuid: Uuid,
    lines: &[ReviseLine],
) -> Result<(bool, Transaction), TransactionError>
where
    D: Database,
    D::Session: TransactionRepo + ProductRepo,
{
    ctx.require(Perm::TransactionCreate)?;
    ctx.require(Perm::TransactionVoid)?;
    revise_shape(lines).map_err(TransactionError::ReviseShape)?;
    let user = ctx.actor.id;
    let stored = db
        .session()
        .await?
        .find_by_client_uuid(user, client_uuid)
        .await?;
    if let Some(t) = stored {
        return Ok((false, t));
    }
    match revise_in_tx(db, user, id, client_uuid, lines).await {
        Ok(t) => Ok((true, t)),
        Err(e) => {
            // A concurrent retry may have won the lock and stored the sale.
            let stored = db
                .session()
                .await?
                .find_by_client_uuid(user, client_uuid)
                .await?;
            stored.map(|t| (false, t)).ok_or(e)
        }
    }
}

async fn revise_in_tx<D>(
    db: &D,
    user: Uuid,
    id: i64,
    client_uuid: Uuid,
    lines: &[ReviseLine],
) -> Result<Transaction, TransactionError>
where
    D: Database,
    D::Session: TransactionRepo + ProductRepo,
{
    let mut s = db.begin().await?;
    let old = s
        .find_for_update(user, id)
        .await?
        .ok_or(TransactionError::NotFound)?;
    if old.status != TransactionStatus::Completed {
        return Err(TransactionError::AlreadyVoided);
    }
    let products = s.lock_many(user, &revise_product_ids(&old, lines)).await?;
    let plan = plan_revision(&old, &products, lines).map_err(|r| match r {
        ReviseRefused::Invalid(i) => TransactionError::LinesInvalid(i),
        ReviseRefused::NoChanges => TransactionError::NoChanges,
        ReviseRefused::TotalOverflow => RepoError::Other("revision total overflows".into()).into(),
    })?;

    // Void first so the new items see the restored stock.
    if !s.void(user, id, None).await? {
        return Err(TransactionError::AlreadyVoided);
    }
    let new_id = s
        .insert_transaction(
            user,
            client_uuid,
            &plan.raw_text,
            plan.total,
            Some(old.occurred_at),
            Some(id),
        )
        .await?
        .ok_or(TransactionError::AlreadyVoided)?;
    for l in &plan.lines {
        // Safety net: the stock was checked in the plan.
        let item = s.insert_snapshot_item(
            new_id,
            l.line_no as i16,
            l.product_id,
            &l.name,
            l.unit_price,
            l.quantity,
        );
        item.await.map_err(|e| match e {
            RepoError::StockNegative => TransactionError::LinesInvalid(ReviseInvalid {
                lines: vec![LineIssue {
                    line_no: l.line_no,
                    problem: LineProblem::StockInsufficient,
                }],
            }),
            e => e.into(),
        })?;
    }
    let found = s.find_by_client_uuid(user, client_uuid).await?;
    let found = found.ok_or_else(|| RepoError::Other("revised transaction missing".into()))?;
    s.commit().await?;
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rust_decimal::Decimal;
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;
    use crate::application::fakes::{FakeDatabase, FakeSession, FixedClock};
    use crate::domain::auth::{Actor, Permissions};
    use crate::domain::transactions::TransactionStatus;

    fn ctx(user: Uuid, perms: &[Perm]) -> Ctx {
        let mut p = Permissions::default();
        for perm in perms {
            p.grant(1, *perm);
        }
        Ctx {
            actor: Actor {
                id: user,
                role_id: 1,
            },
            perms: Arc::new(p),
        }
    }

    fn no_reason() -> Result<Option<String>, TransactionError> {
        Ok(None)
    }

    /// A product with 5 in stock and a committed sale of 2 of it.
    async fn sold(db: &FakeDatabase, user: Uuid) -> (i64, i64) {
        let mut s = db.begin().await.unwrap();
        let product = s.add_product(user, "Kopi", 5000, 5);
        let id = new_sale(&mut s, user, product, 2).await.unwrap();
        s.commit().await.unwrap();
        (product, id)
    }

    async fn new_sale(
        s: &mut FakeSession,
        user: Uuid,
        product: i64,
        qty: i64,
    ) -> Result<i64, RepoError> {
        let id = s
            .insert_transaction(user, Uuid::new_v4(), "kopi", 5000 * qty, None, None)
            .await?
            .unwrap();
        s.insert_item(user, id, 1, product, Decimal::from(qty), 5000)
            .await?;
        Ok(id)
    }

    async fn stock(db: &FakeDatabase, product: i64) -> Decimal {
        db.session().await.unwrap().stock_of(product).unwrap()
    }

    #[tokio::test]
    async fn item_insert_takes_stock_and_a_short_stock_is_refused() {
        let (db, user) = (FakeDatabase::default(), Uuid::new_v4());
        let (product, _) = sold(&db, user).await;
        assert_eq!(stock(&db, product).await, Decimal::from(3));
        let mut s = db.session().await.unwrap();
        assert_eq!(s.movements_of(product), [("sale", Decimal::from(-2))]);

        let err = new_sale(&mut s, user, product, 4).await.unwrap_err();
        assert_eq!(err, RepoError::StockNegative);
        assert_eq!(stock(&db, product).await, Decimal::from(3));
        assert_eq!(s.movements_of(product).len(), 1);
    }

    #[tokio::test]
    async fn void_restores_stock_and_records_the_reason() {
        let (db, user) = (FakeDatabase::default(), Uuid::new_v4());
        let (product, id) = sold(&db, user).await;
        let ctx = ctx(user, &[Perm::TransactionVoid]);

        let read = || Ok(Some("  salah catat ".to_owned()));
        let t = void(&db, &ctx, id, read).await.unwrap();
        assert_eq!(t.status, TransactionStatus::Voided);
        assert_eq!(t.void_reason.as_deref(), Some("salah catat"));
        assert!(t.voided_at.is_some());
        assert_eq!(stock(&db, product).await, Decimal::from(5));
        let mut s = db.session().await.unwrap();
        assert_eq!(
            s.movements_of(product),
            [("sale", Decimal::from(-2)), ("void_sale", Decimal::from(2))]
        );
    }

    #[tokio::test]
    async fn voiding_twice_is_already_voided_and_gives_stock_back_once() {
        let (db, user) = (FakeDatabase::default(), Uuid::new_v4());
        let (product, id) = sold(&db, user).await;
        let ctx = ctx(user, &[Perm::TransactionVoid]);

        void(&db, &ctx, id, no_reason).await.unwrap();
        let err = void(&db, &ctx, id, no_reason).await.unwrap_err();
        assert_eq!(err, TransactionError::AlreadyVoided);
        assert_eq!(stock(&db, product).await, Decimal::from(5));
    }

    #[tokio::test]
    async fn another_users_transaction_is_not_found() {
        let (db, owner) = (FakeDatabase::default(), Uuid::new_v4());
        let (product, id) = sold(&db, owner).await;
        let other = ctx(Uuid::new_v4(), &[Perm::TransactionVoid]);

        let err = void(&db, &other, id, no_reason).await.unwrap_err();
        assert_eq!(err, TransactionError::NotFound);
        let err = void(&db, &other, 999, no_reason).await.unwrap_err();
        assert_eq!(err, TransactionError::NotFound);
        assert_eq!(stock(&db, product).await, Decimal::from(3));
    }

    #[tokio::test]
    async fn void_needs_the_permission_before_the_body_is_read() {
        let (db, user) = (FakeDatabase::default(), Uuid::new_v4());
        let (product, id) = sold(&db, user).await;
        let no_perm = ctx(user, &[Perm::TransactionRead]);

        let bad_body = || Err(TransactionError::InvalidBody("kaput".into()));
        let err = void(&db, &no_perm, id, bad_body).await.unwrap_err();
        assert_eq!(err, TransactionError::Forbidden);
        assert_eq!(stock(&db, product).await, Decimal::from(3));

        let allowed = ctx(user, &[Perm::TransactionVoid]);
        let err = void(&db, &allowed, id, bad_body).await.unwrap_err();
        assert_eq!(err, TransactionError::InvalidBody("kaput".into()));
        let long = || Ok(Some("a".repeat(201)));
        let err = void(&db, &allowed, id, long).await.unwrap_err();
        assert!(matches!(err, TransactionError::Invalid(v) if v.field == "reason"));
    }

    #[tokio::test]
    async fn list_checks_permission_then_date_then_cursor() {
        let (db, user) = (FakeDatabase::default(), Uuid::new_v4());
        let (_, id) = sold(&db, user).await;
        let clock = FixedClock(datetime!(2026-11-17 03:00 UTC));
        let decode = |_: &str| Err(TransactionError::InvalidCursor);
        let call = |ctx: Ctx, date: Option<&'static str>, cursor: Option<&'static str>| {
            let (db, clock) = (db.clone(), FixedClock(clock.0));
            async move { list(&db, &clock, &ctx, date, cursor, decode, 20).await }
        };

        let nobody = ctx(user, &[]);
        let err = call(nobody, Some("nope"), Some("x")).await.err().unwrap();
        assert_eq!(err, TransactionError::Forbidden);
        let reader = ctx(user, &[Perm::TransactionRead]);
        let err = call(reader.clone(), Some("nope"), Some("x"))
            .await
            .err()
            .unwrap();
        assert_eq!(err, TransactionError::InvalidDate);
        let err = call(reader.clone(), None, Some("x")).await.err().unwrap();
        assert_eq!(err, TransactionError::InvalidCursor);

        let day = call(reader, None, None).await.unwrap();
        assert_eq!(day.rows.len(), 1);
        assert_eq!(day.rows[0].id, id);
        let totals = day.day.unwrap();
        assert_eq!((totals.transaction_count, totals.revenue), (1, 10_000));
    }
}
