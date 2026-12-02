//! Transaction storage port, implemented by the database session. Stock is
//! never written here: inserting an item takes stock out and a void puts it
//! back, both through the database triggers.

use std::future::Future;

use rust_decimal::Decimal;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::db::RepoError;
use crate::domain::transactions::{DaySummary, Transaction, TransactionListItem};

/// Every method is scoped to `user`, except the item inserts, whose callers
/// own the transaction they insert into.
pub trait TransactionRepo: Send {
    /// The user's transaction with its items and older versions.
    fn find(
        &mut self,
        user: Uuid,
        id: i64,
    ) -> impl Future<Output = Result<Option<Transaction>, RepoError>> + Send;

    /// Like `find`, but locks the row until the transaction ends.
    fn find_for_update(
        &mut self,
        user: Uuid,
        id: i64,
    ) -> impl Future<Output = Result<Option<Transaction>, RepoError>> + Send;

    /// The user's transaction with this `client_uuid`, if any.
    fn find_by_client_uuid(
        &mut self,
        user: Uuid,
        client_uuid: Uuid,
    ) -> impl Future<Output = Result<Option<Transaction>, RepoError>> + Send;

    /// Voids a completed transaction; the trigger restores stock. `false` if
    /// none matched (not the user's, or already voided).
    fn void(
        &mut self,
        user: Uuid,
        id: i64,
        reason: Option<&str>,
    ) -> impl Future<Output = Result<bool, RepoError>> + Send;

    /// Up to `limit` of the user's transactions on the WIB `date` (revised
    /// ones are hidden), newest first, older than `before` (`occurred_at`, id).
    fn list_day(
        &mut self,
        user: Uuid,
        date: Date,
        before: Option<(OffsetDateTime, i64)>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<TransactionListItem>, RepoError>> + Send;

    /// Completed sales of the WIB `date`; voided ones are not counted.
    fn day_summary(
        &mut self,
        user: Uuid,
        date: Date,
    ) -> impl Future<Output = Result<DaySummary, RepoError>> + Send;

    /// Inserts the transaction row (`occurred_at` defaults to now; `replaces_id`
    /// links a revision to the row it replaces). `None` means the user already
    /// has one with this `client_uuid`.
    fn insert_transaction(
        &mut self,
        user: Uuid,
        client_uuid: Uuid,
        raw_text: &str,
        total: i64,
        occurred_at: Option<OffsetDateTime>,
        replaces_id: Option<i64>,
    ) -> impl Future<Output = Result<Option<i64>, RepoError>> + Send;

    /// Inserts one item. The name snapshot is read from the user's product, and
    /// the price and total come from the caller. A short stock is
    /// `RepoError::StockNegative`.
    fn insert_item(
        &mut self,
        user: Uuid,
        transaction_id: i64,
        line_no: i16,
        product_id: i64,
        quantity: Decimal,
        unit_price: i64,
    ) -> impl Future<Output = Result<(), RepoError>> + Send;

    /// Inserts one item with the given snapshot (`product_id` is `None` for a
    /// deleted product).
    fn insert_snapshot_item(
        &mut self,
        transaction_id: i64,
        line_no: i16,
        product_id: Option<i64>,
        product_name: &str,
        unit_price: i64,
        quantity: Decimal,
    ) -> impl Future<Output = Result<(), RepoError>> + Send;
}
