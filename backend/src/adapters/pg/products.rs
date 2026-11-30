//! Product SQL and row mapping. Every query is scoped by `user_id`. Stock is
//! never UPDATEd here: the `products_initial_stock` trigger turns a non-zero
//! stock on INSERT into an `initial` movement, and `move_stock` inserts
//! movements for everything else.
//!
//! The free functions take a `GenericClient`, so unmoved modules (catat) can
//! call them inside their own transaction.

use rust_decimal::Decimal;
use time::OffsetDateTime;
use tokio_postgres::{GenericClient, Row};
use uuid::Uuid;

use super::PgSession;
use crate::application::ports::db::RepoError;
use crate::application::ports::products::ProductRepo;
use crate::domain::products::{Movement, NewProduct, Product, ProductPatch};
use crate::domain::shared::names::{name_key, normalize_product_name};

const COLUMNS: &str = "id, name, price, stock, photo_key, created_at, updated_at";

impl From<&Row> for Product {
    fn from(row: &Row) -> Self {
        Product {
            id: row.get("id"),
            name: row.get("name"),
            price: row.get("price"),
            stock: row.get("stock"),
            photo_key: row.get("photo_key"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        }
    }
}

/// `%q%` for ILIKE with `%`, `_` and `\` escaped; `None` for a missing or blank `q`.
pub fn like_pattern(q: Option<&str>) -> Option<String> {
    q.map(normalize_product_name)
        .filter(|q| !q.is_empty())
        .map(|q| {
            let escaped = q
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            format!("%{escaped}%")
        })
}

/// All of the user's products by name, optionally filtered by a case-insensitive
/// substring of the name (`%`, `_` and `\` in `q` match literally).
pub async fn list(
    client: &impl GenericClient,
    user_id: Uuid,
    q: Option<&str>,
) -> Result<Vec<Product>, RepoError> {
    let pattern = like_pattern(q);
    let rows = client
        .query(
            &format!(
                "SELECT {COLUMNS} FROM products
                 WHERE user_id = $1 AND ($2::text IS NULL OR name ILIKE $2)
                 ORDER BY lower(name), id"
            ),
            &[&user_id, &pattern],
        )
        .await?;
    Ok(rows.iter().map(Product::from).collect())
}

/// The user's products among `ids`, locked in id order.
pub(crate) async fn lock_many(
    client: &impl GenericClient,
    user_id: Uuid,
    ids: &[i64],
) -> Result<Vec<Product>, RepoError> {
    let rows = client
        .query(
            &format!(
                "SELECT {COLUMNS} FROM products
                  WHERE user_id = $1 AND id = ANY($2) ORDER BY id FOR UPDATE"
            ),
            &[&user_id, &ids],
        )
        .await?;
    Ok(rows.iter().map(Product::from).collect())
}

/// All of the user's products, locked until the transaction ends.
pub(crate) async fn lock_all(
    client: &impl GenericClient,
    user_id: Uuid,
) -> Result<Vec<Product>, RepoError> {
    let rows = client
        .query(
            &format!("SELECT {COLUMNS} FROM products WHERE user_id = $1 FOR UPDATE"),
            &[&user_id],
        )
        .await?;
    Ok(rows.iter().map(Product::from).collect())
}

/// The user's products among `ids`, ordered by id.
pub(crate) async fn by_ids(
    client: &impl GenericClient,
    user_id: Uuid,
    ids: &[i64],
) -> Result<Vec<Product>, RepoError> {
    let rows = client
        .query(
            &format!(
                "SELECT {COLUMNS} FROM products WHERE user_id = $1 AND id = ANY($2) ORDER BY id"
            ),
            &[&user_id, &ids],
        )
        .await?;
    Ok(rows.iter().map(Product::from).collect())
}

pub async fn get(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i64,
) -> Result<Option<Product>, RepoError> {
    let row = client
        .query_opt(
            &format!("SELECT {COLUMNS} FROM products WHERE id = $1 AND user_id = $2"),
            &[&id, &user_id],
        )
        .await?;
    Ok(row.as_ref().map(Product::from))
}

/// Finds the user's product by name, ignoring case and extra spaces.
pub async fn find_by_name(
    client: &impl GenericClient,
    user_id: Uuid,
    name: &str,
) -> Result<Option<Product>, RepoError> {
    let row = client
        .query_opt(
            &format!(
                "SELECT {COLUMNS} FROM products
                 WHERE user_id = $1 AND lower(btrim(name)) = $2"
            ),
            &[&user_id, &name_key(name)],
        )
        .await?;
    Ok(row.as_ref().map(Product::from))
}

/// Inserts a product. A duplicate name is `Conflict::ProductName` (mapped from
/// the unique index). A stock above 0 gets its `initial` movement from the trigger.
pub async fn create(
    client: &impl GenericClient,
    user_id: Uuid,
    new: &NewProduct,
) -> Result<Product, RepoError> {
    let row = client
        .query_one(
            &format!(
                "INSERT INTO products (user_id, name, price, stock) VALUES ($1, $2, $3, $4)
                 RETURNING {COLUMNS}"
            ),
            &[&user_id, &new.name, &new.price, &new.stock],
        )
        .await?;
    Ok(Product::from(&row))
}

/// Locks the product row and returns its stock; `None` if not the user's.
pub async fn lock_stock(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i64,
) -> Result<Option<Decimal>, RepoError> {
    let row = client
        .query_opt(
            "SELECT stock FROM products WHERE id = $1 AND user_id = $2 FOR UPDATE",
            &[&id, &user_id],
        )
        .await?;
    Ok(row.map(|r| r.get(0)))
}

/// Applies the patch's name and price; an omitted field keeps its value.
pub async fn update_fields(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i64,
    patch: &ProductPatch,
) -> Result<(), RepoError> {
    client
        .execute(
            "UPDATE products SET name = COALESCE($3, name), price = COALESCE($4, price)
             WHERE id = $1 AND user_id = $2",
            &[&id, &user_id, &patch.name, &patch.price],
        )
        .await?;
    Ok(())
}

/// Sets the price of one of the user's products. `false` if it is not the user's.
pub async fn set_price(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i64,
    price: i64,
) -> Result<bool, RepoError> {
    let n = client
        .execute(
            "UPDATE products SET price = $3 WHERE id = $1 AND user_id = $2",
            &[&id, &user_id, &price],
        )
        .await?;
    Ok(n == 1)
}

/// Deletes one of the user's products (movements cascade, sale snapshots stay).
/// Returns the deleted row's photo key: `None` when there is no such product,
/// `Some(None)` when it had no photo. After commit, delete the photo object.
pub async fn delete(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i64,
) -> Result<Option<Option<String>>, RepoError> {
    let row = client
        .query_opt(
            "DELETE FROM products WHERE id = $1 AND user_id = $2 RETURNING photo_key",
            &[&id, &user_id],
        )
        .await?;
    Ok(row.map(|r| r.get(0)))
}

/// Clears the user's product photo and returns the previous key, with the same
/// `None` / `Some(None)` meaning as `delete`.
pub async fn clear_photo_key(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i64,
) -> Result<Option<Option<String>>, RepoError> {
    let row = client
        .query_opt(
            "UPDATE products p SET photo_key = NULL FROM
               (SELECT photo_key FROM products WHERE id = $1 AND user_id = $2 FOR UPDATE) old
             WHERE p.id = $1 AND p.user_id = $2 RETURNING old.photo_key",
            &[&id, &user_id],
        )
        .await?;
    Ok(row.map(|r| r.get(0)))
}

/// Points the user's product at a new photo object and returns the previous
/// key: `None` when there is no such product, `Some(None)` when it had no photo.
pub async fn set_photo_key(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i64,
    key: &str,
) -> Result<Option<Option<String>>, RepoError> {
    let row = client
        .query_opt(
            "UPDATE products p SET photo_key = $3 FROM
               (SELECT photo_key FROM products WHERE id = $1 AND user_id = $2 FOR UPDATE) old
             WHERE p.id = $1 AND p.user_id = $2 RETURNING old.photo_key",
            &[&id, &user_id, &key],
        )
        .await?;
    Ok(row.map(|r| r.get(0)))
}

/// Records a stock movement and returns the product's new stock. `delta` must
/// not be 0, and the caller must already know the product is the user's.
/// `reason` is a `stock_reason` value; going below 0 is `RepoError::StockNegative`.
pub async fn move_stock(
    client: &impl GenericClient,
    product_id: i64,
    delta: Decimal,
    reason: &str,
    note: Option<&str>,
) -> Result<Decimal, RepoError> {
    let row = client
        .query_one(
            "INSERT INTO stock_movements (product_id, reason, delta, stock_after, note)
             VALUES ($1, $2::text::stock_reason, $3, 0, $4) RETURNING stock_after",
            &[&product_id, &reason, &delta, &note],
        )
        .await?;
    Ok(row.get(0))
}

/// Up to `limit` movements of a product's stock ledger, newest first, older
/// than `before` when given. The caller checks the product's ownership first.
pub async fn list_movements(
    client: &impl GenericClient,
    product_id: i64,
    before: Option<(OffsetDateTime, i64)>,
    limit: i64,
) -> Result<Vec<Movement>, RepoError> {
    let (at, id) = (before.map(|b| b.0), before.map(|b| b.1));
    let rows = client
        .query(
            "SELECT m.id, m.reason::text, m.delta, m.stock_after, m.note, m.created_at, ti.transaction_id
             FROM stock_movements m
             LEFT JOIN transaction_items ti ON ti.id = m.transaction_item_id
             WHERE m.product_id = $1
               AND ($2::timestamptz IS NULL OR (m.created_at, m.id) < ($2, $3))
             ORDER BY m.created_at DESC, m.id DESC
             LIMIT $4",
            &[&product_id, &at, &id, &limit],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| Movement {
            id: r.get(0),
            reason: r.get(1),
            delta: r.get(2),
            stock_after: r.get(3),
            note: r.get(4),
            created_at: r.get(5),
            transaction_id: r.get(6),
        })
        .collect())
}

impl ProductRepo for PgSession {
    async fn list(&mut self, user: Uuid, q: Option<&str>) -> Result<Vec<Product>, RepoError> {
        list(self.client(), user, q).await
    }

    async fn get(&mut self, user: Uuid, id: i64) -> Result<Option<Product>, RepoError> {
        get(self.client(), user, id).await
    }

    async fn create(&mut self, user: Uuid, new: &NewProduct) -> Result<Product, RepoError> {
        create(self.client(), user, new).await
    }

    async fn lock_stock(&mut self, user: Uuid, id: i64) -> Result<Option<Decimal>, RepoError> {
        lock_stock(self.client(), user, id).await
    }

    async fn lock_many(&mut self, user: Uuid, ids: &[i64]) -> Result<Vec<Product>, RepoError> {
        lock_many(self.client(), user, ids).await
    }

    async fn lock_all(&mut self, user: Uuid) -> Result<Vec<Product>, RepoError> {
        lock_all(self.client(), user).await
    }

    async fn by_ids(&mut self, user: Uuid, ids: &[i64]) -> Result<Vec<Product>, RepoError> {
        by_ids(self.client(), user, ids).await
    }

    async fn update_fields(
        &mut self,
        user: Uuid,
        id: i64,
        patch: &ProductPatch,
    ) -> Result<(), RepoError> {
        update_fields(self.client(), user, id, patch).await
    }

    async fn set_price(&mut self, user: Uuid, id: i64, price: i64) -> Result<bool, RepoError> {
        set_price(self.client(), user, id, price).await
    }

    async fn move_stock(
        &mut self,
        product_id: i64,
        delta: Decimal,
        reason: &str,
        note: Option<&str>,
    ) -> Result<Decimal, RepoError> {
        move_stock(self.client(), product_id, delta, reason, note).await
    }

    async fn delete(&mut self, user: Uuid, id: i64) -> Result<Option<Option<String>>, RepoError> {
        delete(self.client(), user, id).await
    }

    async fn set_photo_key(
        &mut self,
        user: Uuid,
        id: i64,
        key: &str,
    ) -> Result<Option<Option<String>>, RepoError> {
        set_photo_key(self.client(), user, id, key).await
    }

    async fn clear_photo_key(
        &mut self,
        user: Uuid,
        id: i64,
    ) -> Result<Option<Option<String>>, RepoError> {
        clear_photo_key(self.client(), user, id).await
    }

    async fn list_movements(
        &mut self,
        product_id: i64,
        before: Option<(OffsetDateTime, i64)>,
        limit: i64,
    ) -> Result<Vec<Movement>, RepoError> {
        list_movements(self.client(), product_id, before, limit).await
    }
}
