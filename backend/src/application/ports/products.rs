//! Product storage port, implemented by the database session. Stock is never
//! written directly: `move_stock` records a movement and the database applies it.

use std::future::Future;

use rust_decimal::Decimal;
use time::OffsetDateTime;
use uuid::Uuid;

use super::db::RepoError;
use crate::domain::products::{Movement, NewProduct, Product, ProductPatch};

/// Every method is scoped to `user`, except `move_stock` and `list_movements`,
/// whose callers have already found the product among the user's.
pub trait ProductRepo: Send {
    /// The user's products by name, optionally filtered by a case-insensitive
    /// substring of the name (`%`, `_` and `\` in `q` match literally).
    fn list(
        &mut self,
        user: Uuid,
        q: Option<&str>,
    ) -> impl Future<Output = Result<Vec<Product>, RepoError>> + Send;

    fn get(
        &mut self,
        user: Uuid,
        id: i64,
    ) -> impl Future<Output = Result<Option<Product>, RepoError>> + Send;

    /// Inserts a product. A duplicate name is `Conflict::ProductName`; a stock
    /// above 0 gets its `initial` movement from the database.
    fn create(
        &mut self,
        user: Uuid,
        new: &NewProduct,
    ) -> impl Future<Output = Result<Product, RepoError>> + Send;

    /// Locks the product row and returns its stock; `None` if not the user's.
    fn lock_stock(
        &mut self,
        user: Uuid,
        id: i64,
    ) -> impl Future<Output = Result<Option<Decimal>, RepoError>> + Send;

    /// Locks the user's products among `ids` (in id order) and returns them;
    /// ids that are not theirs are left out.
    fn lock_many(
        &mut self,
        user: Uuid,
        ids: &[i64],
    ) -> impl Future<Output = Result<Vec<Product>, RepoError>> + Send;

    /// Locks all of the user's products (until the transaction ends) and returns them.
    fn lock_all(
        &mut self,
        user: Uuid,
    ) -> impl Future<Output = Result<Vec<Product>, RepoError>> + Send;

    /// The user's products among `ids`, ordered by id, without locking them.
    fn by_ids(
        &mut self,
        user: Uuid,
        ids: &[i64],
    ) -> impl Future<Output = Result<Vec<Product>, RepoError>> + Send;

    /// Applies the patch's name and price (stock goes through `move_stock`).
    fn update_fields(
        &mut self,
        user: Uuid,
        id: i64,
        patch: &ProductPatch,
    ) -> impl Future<Output = Result<(), RepoError>> + Send;

    /// Sets the price; `false` if the product is not the user's.
    fn set_price(
        &mut self,
        user: Uuid,
        id: i64,
        price: i64,
    ) -> impl Future<Output = Result<bool, RepoError>> + Send;

    /// Records a movement and returns the new stock. Going below 0 is
    /// `RepoError::StockNegative`.
    fn move_stock(
        &mut self,
        product_id: i64,
        delta: Decimal,
        reason: &str,
        note: Option<&str>,
    ) -> impl Future<Output = Result<Decimal, RepoError>> + Send;

    /// Deletes the product (movements go with it). The outer `None` is "no
    /// such product", the inner one "it had no photo".
    fn delete(
        &mut self,
        user: Uuid,
        id: i64,
    ) -> impl Future<Output = Result<Option<Option<String>>, RepoError>> + Send;

    /// Points the product at a new photo object and returns the previous key
    /// (same `None` / `Some(None)` meaning as `delete`).
    fn set_photo_key(
        &mut self,
        user: Uuid,
        id: i64,
        key: &str,
    ) -> impl Future<Output = Result<Option<Option<String>>, RepoError>> + Send;

    /// Clears the photo key and returns the previous one.
    fn clear_photo_key(
        &mut self,
        user: Uuid,
        id: i64,
    ) -> impl Future<Output = Result<Option<Option<String>>, RepoError>> + Send;

    /// Up to `limit` movements, newest first, older than `before` (`created_at`, id).
    fn list_movements(
        &mut self,
        product_id: i64,
        before: Option<(OffsetDateTime, i64)>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<Movement>, RepoError>> + Send;
}
