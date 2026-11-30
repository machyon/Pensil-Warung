//! Transaction SQL and row mapping. Every query is scoped by `user_id`. Stock
//! is never touched here: the item and status triggers write the movements.
//!
//! The free functions take a `GenericClient`, so unmoved modules (catat,
//! revise) can call them inside their own transaction.

use std::collections::HashMap;

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use time::{Date, OffsetDateTime};
use tokio_postgres::{GenericClient, Row};
use uuid::Uuid;

use super::PgSession;
use crate::application::ports::db::RepoError;
use crate::application::ports::transactions::TransactionRepo;
use crate::domain::shared::money::line_total;
use crate::domain::shared::time::wib_day_bounds;
use crate::domain::transactions::{
    DaySummary, HistoryEntry, Transaction, TransactionItem, TransactionListItem, TransactionStatus,
};

/// Columns `Transaction::new` reads.
const TRANSACTION_COLUMNS: &str =
    "id, raw_text, total, status::text AS status, occurred_at, voided_at, void_reason, replaces_id,
     (SELECT r.id FROM transactions r WHERE r.replaces_id = transactions.id) AS replaced_by_id";

fn status_of(r: &Row) -> TransactionStatus {
    match r.get::<_, String>("status").as_str() {
        "voided" => TransactionStatus::Voided,
        _ => TransactionStatus::Completed,
    }
}

impl From<&Row> for TransactionItem {
    /// Columns: `id, line_no, product_id, product_name, unit_price, quantity, line_total`.
    fn from(r: &Row) -> Self {
        TransactionItem {
            id: r.get("id"),
            line_no: r.get("line_no"),
            product_id: r.get("product_id"),
            product_name: r.get("product_name"),
            unit_price: r.get("unit_price"),
            quantity: r.get::<_, Decimal>("quantity").to_i64().unwrap_or_default(),
            line_total: r.get("line_total"),
        }
    }
}

impl Transaction {
    /// `row` columns: `id, raw_text, total, status` (text), `occurred_at`,
    /// `voided_at`, `void_reason`, `replaces_id`, `replaced_by_id`.
    fn new(row: &Row, items: Vec<TransactionItem>, history: Vec<HistoryEntry>) -> Self {
        Transaction {
            id: row.get("id"),
            raw_text: row.get("raw_text"),
            total: row.get("total"),
            status: status_of(row),
            occurred_at: row.get("occurred_at"),
            voided_at: row.get("voided_at"),
            void_reason: row.get("void_reason"),
            replaces_id: row.get("replaces_id"),
            replaced_by_id: row.get("replaced_by_id"),
            history,
            items,
        }
    }
}

/// Adds a transaction row's items (in `line_no` order) and its older versions.
async fn with_items(
    client: &impl GenericClient,
    user_id: Uuid,
    row: &Row,
) -> Result<Transaction, RepoError> {
    let items = client
        .query(
            "SELECT id, line_no, product_id, product_name, unit_price, quantity, line_total
               FROM transaction_items WHERE transaction_id = $1 ORDER BY line_no",
            &[&row.get::<_, i64>("id")],
        )
        .await?;
    let items = items.iter().map(TransactionItem::from).collect();
    let history = history(client, user_id, row.get("replaces_id")).await?;
    Ok(Transaction::new(row, items, history))
}

/// Every version before `replaces_id`, newest first.
async fn history(
    client: &impl GenericClient,
    user_id: Uuid,
    replaces_id: Option<i64>,
) -> Result<Vec<HistoryEntry>, RepoError> {
    let Some(start) = replaces_id else {
        return Ok(Vec::new());
    };
    let rows = client
        .query(
            "WITH RECURSIVE chain (id, replaces_id, depth) AS (
                 SELECT id, replaces_id, 1 FROM transactions WHERE id = $1 AND user_id = $2
                 UNION ALL
                 SELECT t.id, t.replaces_id, c.depth + 1
                   FROM transactions t JOIN chain c ON t.id = c.replaces_id
                  WHERE t.user_id = $2)
             SELECT t.id, t.raw_text, t.total, t.occurred_at, t.voided_at
               FROM chain c JOIN transactions t ON t.id = c.id ORDER BY c.depth",
            &[&start, &user_id],
        )
        .await?;
    let ids: Vec<i64> = rows.iter().map(|r| r.get("id")).collect();
    let item_rows = client
        .query(
            "SELECT transaction_id, id, line_no, product_id, product_name, unit_price, quantity, line_total
               FROM transaction_items WHERE transaction_id = ANY($1) ORDER BY transaction_id, line_no",
            &[&ids],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| {
            let id: i64 = r.get("id");
            HistoryEntry {
                id,
                raw_text: r.get("raw_text"),
                total: r.get("total"),
                occurred_at: r.get("occurred_at"),
                revised_at: r.get("voided_at"),
                items: item_rows
                    .iter()
                    .filter(|i| i.get::<_, i64>("transaction_id") == id)
                    .map(TransactionItem::from)
                    .collect(),
            }
        })
        .collect())
}

/// The user's transaction with its items; `None` if it is not theirs.
pub(crate) async fn find(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i64,
) -> Result<Option<Transaction>, RepoError> {
    let row = client
        .query_opt(
            &format!(
                "SELECT {TRANSACTION_COLUMNS} FROM transactions WHERE user_id = $1 AND id = $2"
            ),
            &[&user_id, &id],
        )
        .await?;
    match row {
        Some(row) => Ok(Some(with_items(client, user_id, &row).await?)),
        None => Ok(None),
    }
}

/// `find`, locking the transaction row until the DB transaction ends.
pub(crate) async fn find_for_update(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i64,
) -> Result<Option<Transaction>, RepoError> {
    let row = client
        .query_opt(
            &format!(
                "SELECT {TRANSACTION_COLUMNS} FROM transactions
                  WHERE user_id = $1 AND id = $2 FOR UPDATE"
            ),
            &[&user_id, &id],
        )
        .await?;
    match row {
        Some(row) => Ok(Some(with_items(client, user_id, &row).await?)),
        None => Ok(None),
    }
}

/// The user's transaction with this `client_uuid`, with its items, if any.
pub(crate) async fn find_by_client_uuid(
    client: &impl GenericClient,
    user_id: Uuid,
    client_uuid: Uuid,
) -> Result<Option<Transaction>, RepoError> {
    let Some(row) = client
        .query_opt(
            &format!("SELECT {TRANSACTION_COLUMNS} FROM transactions WHERE user_id = $1 AND client_uuid = $2"),
            &[&user_id, &client_uuid],
        )
        .await?
    else {
        return Ok(None);
    };
    Ok(Some(with_items(client, user_id, &row).await?))
}

/// Voids a completed transaction (the DB trigger restores stock). `false` when
/// nothing matched: not the user's, or not completed.
pub(crate) async fn void(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i64,
    reason: Option<&str>,
) -> Result<bool, RepoError> {
    let n = client
        .execute(
            "UPDATE transactions
                SET status = 'voided', voided_at = now(), void_reason = $3
              WHERE id = $1 AND user_id = $2 AND status = 'completed'",
            &[&id, &user_id, &reason],
        )
        .await?;
    Ok(n > 0)
}

/// `limit` rows of the day, then all their items in a second query: two
/// queries however many rows.
pub(crate) async fn list_day(
    client: &impl GenericClient,
    user_id: Uuid,
    date: Date,
    before: Option<(OffsetDateTime, i64)>,
    limit: i64,
) -> Result<Vec<TransactionListItem>, RepoError> {
    let (start, end) = wib_day_bounds(date);
    let rows = client
        .query(
            "SELECT id, occurred_at, total, status::text AS status
               FROM transactions
              WHERE user_id = $1 AND occurred_at >= $2 AND occurred_at < $3
                AND NOT EXISTS (SELECT 1 FROM transactions r WHERE r.replaces_id = transactions.id)
                AND ($4::timestamptz IS NULL
                     OR (occurred_at, id) < ($4::timestamptz, $5::bigint))
              ORDER BY occurred_at DESC, id DESC
              LIMIT $6",
            &[
                &user_id,
                &start,
                &end,
                &before.map(|c| c.0),
                &before.map(|c| c.1),
                &limit,
            ],
        )
        .await?;
    let ids: Vec<i64> = rows.iter().map(|r| r.get("id")).collect();
    let item_rows = client
        .query(
            "SELECT transaction_id, product_name, quantity
               FROM transaction_items WHERE transaction_id = ANY($1)
              ORDER BY transaction_id, line_no",
            &[&ids],
        )
        .await?;
    let mut items: HashMap<i64, Vec<(String, i64)>> = HashMap::new();
    for r in &item_rows {
        let qty = r.get::<_, Decimal>("quantity").to_i64().unwrap_or_default();
        items
            .entry(r.get("transaction_id"))
            .or_default()
            .push((r.get("product_name"), qty));
    }
    Ok(rows
        .iter()
        .map(|r| TransactionListItem {
            id: r.get("id"),
            occurred_at: r.get("occurred_at"),
            total: r.get("total"),
            status: status_of(r),
            lines: items.remove(&r.get::<_, i64>("id")).unwrap_or_default(),
        })
        .collect())
}

/// Completed sales on the day; voided ones are not counted.
pub(crate) async fn day_summary(
    client: &impl GenericClient,
    user_id: Uuid,
    date: Date,
) -> Result<DaySummary, RepoError> {
    let (start, end) = wib_day_bounds(date);
    let row = client
        .query_one(
            "SELECT count(*) AS n, COALESCE(sum(total), 0)::bigint AS revenue
               FROM transactions
              WHERE user_id = $1 AND occurred_at >= $2 AND occurred_at < $3
                AND status = 'completed'",
            &[&user_id, &start, &end],
        )
        .await?;
    Ok(DaySummary {
        date,
        transaction_count: row.get("n"),
        revenue: row.get("revenue"),
    })
}

/// Inserts the transaction row (`occurred_at` defaults to now; `replaces_id`
/// links a revision to the row it replaces). `None` means the user already has one with this
/// `client_uuid` (a concurrent duplicate won): the caller replays it.
pub(crate) async fn insert_transaction(
    client: &impl GenericClient,
    user_id: Uuid,
    client_uuid: Uuid,
    raw_text: &str,
    total: i64,
    occurred_at: Option<OffsetDateTime>,
    replaces_id: Option<i64>,
) -> Result<Option<i64>, RepoError> {
    let row = client
        .query_opt(
            "INSERT INTO transactions (user_id, client_uuid, raw_text, total, occurred_at, replaces_id)
             VALUES ($1, $2, $3, $4, COALESCE($5, now()), $6)
             ON CONFLICT ON CONSTRAINT transactions_client_uuid_key DO NOTHING
             RETURNING id",
            &[
                &user_id,
                &client_uuid,
                &raw_text,
                &total,
                &occurred_at,
                &replaces_id,
            ],
        )
        .await?;
    Ok(row.map(|r| r.get(0)))
}

/// Inserts one item. The name snapshot is read from the user's product, and the
/// price and total come from the plan, never from the client. The trigger
/// records the `sale` movement (and a short stock is `StockNegative`).
pub(crate) async fn insert_item(
    client: &impl GenericClient,
    user_id: Uuid,
    transaction_id: i64,
    line_no: i16,
    product_id: i64,
    quantity: Decimal,
    unit_price: i64,
) -> Result<(), RepoError> {
    let total = line_total(quantity, unit_price)
        .ok_or_else(|| RepoError::Other("line total overflows".into()))?;
    let n = client
        .execute(
            "INSERT INTO transaction_items
               (transaction_id, product_id, line_no, product_name, unit_price, quantity, line_total)
             SELECT $1::bigint, p.id, $3::smallint, p.name, $4::bigint, $5::numeric, $6::bigint
               FROM products p WHERE p.id = $2 AND p.user_id = $7",
            &[
                &transaction_id,
                &product_id,
                &line_no,
                &unit_price,
                &quantity,
                &total,
                &user_id,
            ],
        )
        .await?;
    if n != 1 {
        return Err(RepoError::Other("item product not found".into()));
    }
    Ok(())
}

/// Inserts one item with the given snapshot (a revision keeps old names and
/// prices; `product_id` is `None` for a deleted product). The trigger records
/// the `sale` movement when there is a product.
pub(crate) async fn insert_snapshot_item(
    client: &impl GenericClient,
    transaction_id: i64,
    line_no: i16,
    product_id: Option<i64>,
    product_name: &str,
    unit_price: i64,
    quantity: Decimal,
) -> Result<(), RepoError> {
    let total = line_total(quantity, unit_price)
        .ok_or_else(|| RepoError::Other("line total overflows".into()))?;
    client
        .execute(
            "INSERT INTO transaction_items
               (transaction_id, product_id, line_no, product_name, unit_price, quantity, line_total)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            &[
                &transaction_id,
                &product_id,
                &line_no,
                &product_name,
                &unit_price,
                &quantity,
                &total,
            ],
        )
        .await?;
    Ok(())
}

impl TransactionRepo for PgSession {
    async fn find(&mut self, user: Uuid, id: i64) -> Result<Option<Transaction>, RepoError> {
        find(self.client(), user, id).await
    }

    async fn find_for_update(
        &mut self,
        user: Uuid,
        id: i64,
    ) -> Result<Option<Transaction>, RepoError> {
        find_for_update(self.client(), user, id).await
    }

    async fn find_by_client_uuid(
        &mut self,
        user: Uuid,
        client_uuid: Uuid,
    ) -> Result<Option<Transaction>, RepoError> {
        find_by_client_uuid(self.client(), user, client_uuid).await
    }

    async fn void(&mut self, user: Uuid, id: i64, reason: Option<&str>) -> Result<bool, RepoError> {
        void(self.client(), user, id, reason).await
    }

    async fn list_day(
        &mut self,
        user: Uuid,
        date: Date,
        before: Option<(OffsetDateTime, i64)>,
        limit: i64,
    ) -> Result<Vec<TransactionListItem>, RepoError> {
        list_day(self.client(), user, date, before, limit).await
    }

    async fn day_summary(&mut self, user: Uuid, date: Date) -> Result<DaySummary, RepoError> {
        day_summary(self.client(), user, date).await
    }

    async fn insert_transaction(
        &mut self,
        user: Uuid,
        client_uuid: Uuid,
        raw_text: &str,
        total: i64,
        occurred_at: Option<OffsetDateTime>,
        replaces_id: Option<i64>,
    ) -> Result<Option<i64>, RepoError> {
        insert_transaction(
            self.client(),
            user,
            client_uuid,
            raw_text,
            total,
            occurred_at,
            replaces_id,
        )
        .await
    }

    async fn insert_item(
        &mut self,
        user: Uuid,
        transaction_id: i64,
        line_no: i16,
        product_id: i64,
        quantity: Decimal,
        unit_price: i64,
    ) -> Result<(), RepoError> {
        insert_item(
            self.client(),
            user,
            transaction_id,
            line_no,
            product_id,
            quantity,
            unit_price,
        )
        .await
    }

    async fn insert_snapshot_item(
        &mut self,
        transaction_id: i64,
        line_no: i16,
        product_id: Option<i64>,
        product_name: &str,
        unit_price: i64,
        quantity: Decimal,
    ) -> Result<(), RepoError> {
        insert_snapshot_item(
            self.client(),
            transaction_id,
            line_no,
            product_id,
            product_name,
            unit_price,
            quantity,
        )
        .await
    }
}
