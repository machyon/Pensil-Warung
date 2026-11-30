//! In-memory products, stock movements and transactions. The database
//! triggers are emulated here: an item insert lowers stock and writes a `sale`
//! movement, a void raises it back with `void_sale`, and stock below zero is
//! `RepoError::StockNegative`. Revision history is not kept.
//! The product repo emulates what the transaction use cases need: `lock_many`,
//! `lock_all`, `by_ids`, `create` (unique name per user, the `initial`
//! movement), `set_price`, `move_stock` and `delete`; photos and movement
//! listings are not emulated.

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use time::macros::datetime;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::{FakeSession, Store};
use crate::application::ports::db::{Conflict, RepoError};
use crate::application::ports::products::ProductRepo;
use crate::application::ports::transactions::TransactionRepo;
use crate::domain::products::{Movement, NewProduct, Product, ProductPatch};
use crate::domain::shared::money::line_total;
use crate::domain::shared::names::name_key;
use crate::domain::shared::time::wib_day_bounds;
use crate::domain::transactions::{
    DaySummary, Transaction, TransactionItem, TransactionListItem, TransactionStatus,
};

/// What the database would say `now()` is.
const NOW: OffsetDateTime = datetime!(2026-11-17 03:00 UTC);

#[derive(Clone)]
pub(super) struct FakeProduct {
    id: i64,
    user: Uuid,
    name: String,
    price: i64,
    stock: Decimal,
}

#[derive(Clone)]
pub(super) struct FakeMovement {
    product_id: i64,
    reason: &'static str,
    delta: Decimal,
}

#[derive(Clone)]
pub(super) struct FakeTransaction {
    id: i64,
    user: Uuid,
    client_uuid: Uuid,
    raw_text: String,
    total: i64,
    status: TransactionStatus,
    occurred_at: OffsetDateTime,
    voided_at: Option<OffsetDateTime>,
    void_reason: Option<String>,
    replaces_id: Option<i64>,
    items: Vec<TransactionItem>,
}

impl Store {
    /// The `apply_stock_movement` trigger: stock may not go below zero.
    fn move_stock(
        &mut self,
        product_id: i64,
        reason: &'static str,
        delta: Decimal,
    ) -> Result<(), RepoError> {
        let product = self.products.iter_mut().find(|p| p.id == product_id);
        let product = product.ok_or_else(|| RepoError::Other("no such product".into()))?;
        if product.stock + delta < Decimal::ZERO {
            return Err(RepoError::StockNegative);
        }
        product.stock += delta;
        self.movements.push(FakeMovement {
            product_id,
            reason,
            delta,
        });
        Ok(())
    }

    fn insert_item(
        &mut self,
        transaction_id: i64,
        item: TransactionItem,
        quantity: Decimal,
    ) -> Result<(), RepoError> {
        // The `item_sale_stock` trigger runs before the row is kept.
        if let Some(product_id) = item.product_id {
            self.move_stock(product_id, "sale", -quantity)?;
        }
        let t = self
            .transactions
            .iter_mut()
            .find(|t| t.id == transaction_id);
        t.ok_or_else(|| RepoError::Other("no such transaction".into()))?
            .items
            .push(item);
        Ok(())
    }

    fn view(&self, t: &FakeTransaction) -> Transaction {
        Transaction {
            id: t.id,
            raw_text: t.raw_text.clone(),
            total: t.total,
            status: t.status,
            occurred_at: t.occurred_at,
            voided_at: t.voided_at,
            void_reason: t.void_reason.clone(),
            replaces_id: t.replaces_id,
            replaced_by_id: self
                .transactions
                .iter()
                .find(|r| r.replaces_id == Some(t.id))
                .map(|r| r.id),
            history: Vec::new(),
            items: t.items.clone(),
        }
    }
}

/// Test setup and checks that look at the store directly.
impl FakeSession {
    /// A product with this stock (the `initial` movement is skipped).
    pub fn add_product(&mut self, user: Uuid, name: &str, price: i64, stock: i64) -> i64 {
        let mut store = self.store.lock().unwrap();
        let id = store.next_id();
        store.products.push(FakeProduct {
            id,
            user,
            name: name.to_owned(),
            price,
            stock: Decimal::from(stock),
        });
        id
    }

    pub fn stock_of(&mut self, product_id: i64) -> Option<Decimal> {
        let store = self.store.lock().unwrap();
        store
            .products
            .iter()
            .find(|p| p.id == product_id)
            .map(|p| p.stock)
    }

    /// The `(reason, delta)` of the product's movements, oldest first.
    pub fn movements_of(&mut self, product_id: i64) -> Vec<(&'static str, Decimal)> {
        let store = self.store.lock().unwrap();
        let of_product = store
            .movements
            .iter()
            .filter(|m| m.product_id == product_id);
        of_product.map(|m| (m.reason, m.delta)).collect()
    }
}

impl TransactionRepo for FakeSession {
    async fn find(&mut self, user: Uuid, id: i64) -> Result<Option<Transaction>, RepoError> {
        let store = self.store.lock().unwrap();
        let found = store
            .transactions
            .iter()
            .find(|t| t.id == id && t.user == user);
        Ok(found.map(|t| store.view(t)))
    }

    async fn find_for_update(
        &mut self,
        user: Uuid,
        id: i64,
    ) -> Result<Option<Transaction>, RepoError> {
        self.find(user, id).await
    }

    async fn find_by_client_uuid(
        &mut self,
        user: Uuid,
        client_uuid: Uuid,
    ) -> Result<Option<Transaction>, RepoError> {
        let store = self.store.lock().unwrap();
        let found = store
            .transactions
            .iter()
            .find(|t| t.user == user && t.client_uuid == client_uuid);
        Ok(found.map(|t| store.view(t)))
    }

    /// The `transaction_void_stock` trigger gives each item's stock back.
    async fn void(&mut self, user: Uuid, id: i64, reason: Option<&str>) -> Result<bool, RepoError> {
        let mut store = self.store.lock().unwrap();
        let Some(t) = store
            .transactions
            .iter_mut()
            .find(|t| t.id == id && t.user == user && t.status == TransactionStatus::Completed)
        else {
            return Ok(false);
        };
        t.status = TransactionStatus::Voided;
        t.voided_at = Some(NOW);
        t.void_reason = reason.map(str::to_owned);
        let items = t.items.clone();
        for item in items {
            if let Some(product_id) = item.product_id {
                store.move_stock(product_id, "void_sale", Decimal::from(item.quantity))?;
            }
        }
        Ok(true)
    }

    async fn list_day(
        &mut self,
        user: Uuid,
        date: Date,
        before: Option<(OffsetDateTime, i64)>,
        limit: i64,
    ) -> Result<Vec<TransactionListItem>, RepoError> {
        let (start, end) = wib_day_bounds(date);
        let store = self.store.lock().unwrap();
        let mut rows: Vec<&FakeTransaction> = store
            .transactions
            .iter()
            .filter(|t| t.user == user && t.occurred_at >= start && t.occurred_at < end)
            .filter(|t| {
                !store
                    .transactions
                    .iter()
                    .any(|r| r.replaces_id == Some(t.id))
            })
            .filter(|t| before.is_none_or(|b| (t.occurred_at, t.id) < b))
            .collect();
        rows.sort_by_key(|t| std::cmp::Reverse((t.occurred_at, t.id)));
        Ok(rows
            .into_iter()
            .take(limit as usize)
            .map(|t| TransactionListItem {
                id: t.id,
                occurred_at: t.occurred_at,
                total: t.total,
                status: t.status,
                lines: t
                    .items
                    .iter()
                    .map(|i| (i.product_name.clone(), i.quantity))
                    .collect(),
            })
            .collect())
    }

    async fn day_summary(&mut self, user: Uuid, date: Date) -> Result<DaySummary, RepoError> {
        let (start, end) = wib_day_bounds(date);
        let store = self.store.lock().unwrap();
        let day = store.transactions.iter().filter(|t| {
            t.user == user
                && t.occurred_at >= start
                && t.occurred_at < end
                && t.status == TransactionStatus::Completed
        });
        let (count, revenue) = day.fold((0, 0), |(n, sum), t| (n + 1, sum + t.total));
        Ok(DaySummary {
            date,
            transaction_count: count,
            revenue,
        })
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
        let mut store = self.store.lock().unwrap();
        if store
            .transactions
            .iter()
            .any(|t| t.user == user && t.client_uuid == client_uuid)
        {
            return Ok(None);
        }
        let id = store.next_id();
        store.transactions.push(FakeTransaction {
            id,
            user,
            client_uuid,
            raw_text: raw_text.to_owned(),
            total,
            status: TransactionStatus::Completed,
            occurred_at: occurred_at.unwrap_or(NOW),
            voided_at: None,
            void_reason: None,
            replaces_id,
            items: Vec::new(),
        });
        Ok(Some(id))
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
        let mut store = self.store.lock().unwrap();
        let product = store
            .products
            .iter()
            .find(|p| p.id == product_id && p.user == user);
        let name = product
            .ok_or_else(|| RepoError::Other("item product not found".into()))?
            .name
            .clone();
        let item = snapshot(
            &mut store,
            line_no,
            Some(product_id),
            name,
            unit_price,
            quantity,
        )?;
        store.insert_item(transaction_id, item, quantity)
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
        let mut store = self.store.lock().unwrap();
        let name = product_name.to_owned();
        let item = snapshot(&mut store, line_no, product_id, name, unit_price, quantity)?;
        store.insert_item(transaction_id, item, quantity)
    }
}

fn snapshot(
    store: &mut Store,
    line_no: i16,
    product_id: Option<i64>,
    product_name: String,
    unit_price: i64,
    quantity: Decimal,
) -> Result<TransactionItem, RepoError> {
    let line_total = line_total(quantity, unit_price)
        .ok_or_else(|| RepoError::Other("line total overflows".into()))?;
    Ok(TransactionItem {
        id: store.next_id(),
        line_no,
        product_id,
        product_name,
        unit_price,
        quantity: quantity.to_i64().unwrap_or_default(),
        line_total,
    })
}

impl FakeProduct {
    fn view(&self) -> Product {
        Product {
            id: self.id,
            name: self.name.clone(),
            price: self.price,
            stock: self.stock,
            photo_key: None,
            created_at: NOW,
            updated_at: NOW,
        }
    }
}

impl ProductRepo for FakeSession {
    async fn lock_many(&mut self, user: Uuid, ids: &[i64]) -> Result<Vec<Product>, RepoError> {
        let store = self.store.lock().unwrap();
        let mut found: Vec<&FakeProduct> = store
            .products
            .iter()
            .filter(|p| p.user == user && ids.contains(&p.id))
            .collect();
        found.sort_by_key(|p| p.id);
        Ok(found.into_iter().map(FakeProduct::view).collect())
    }

    async fn by_ids(&mut self, user: Uuid, ids: &[i64]) -> Result<Vec<Product>, RepoError> {
        self.lock_many(user, ids).await
    }

    async fn lock_all(&mut self, user: Uuid) -> Result<Vec<Product>, RepoError> {
        let store = self.store.lock().unwrap();
        let mine = store.products.iter().filter(|p| p.user == user);
        Ok(mine.map(FakeProduct::view).collect())
    }

    /// The unique name index and the `products_initial_stock` trigger.
    async fn create(&mut self, user: Uuid, new: &NewProduct) -> Result<Product, RepoError> {
        let mut store = self.store.lock().unwrap();
        let key = name_key(&new.name);
        if store
            .products
            .iter()
            .any(|p| p.user == user && name_key(&p.name) == key)
        {
            return Err(RepoError::Conflict(Conflict::ProductName));
        }
        let id = store.next_id();
        let product = FakeProduct {
            id,
            user,
            name: new.name.clone(),
            price: new.price,
            stock: Decimal::ZERO,
        };
        let view = product.view();
        store.products.push(product);
        if new.stock > Decimal::ZERO {
            store.move_stock(id, "initial", new.stock)?;
        }
        Ok(Product {
            stock: new.stock,
            ..view
        })
    }

    async fn set_price(&mut self, user: Uuid, id: i64, price: i64) -> Result<bool, RepoError> {
        let mut store = self.store.lock().unwrap();
        let found = store
            .products
            .iter_mut()
            .find(|p| p.id == id && p.user == user);
        Ok(found.map(|p| p.price = price).is_some())
    }

    async fn move_stock(
        &mut self,
        product_id: i64,
        delta: Decimal,
        reason: &str,
        _note: Option<&str>,
    ) -> Result<Decimal, RepoError> {
        let reason = match reason {
            "restock" => "restock",
            "adjustment" => "adjustment",
            _ => return Err(RepoError::Invalid),
        };
        let mut store = self.store.lock().unwrap();
        store.move_stock(product_id, reason, delta)?;
        let product = store.products.iter().find(|p| p.id == product_id);
        Ok(product.map(|p| p.stock).unwrap_or_default())
    }

    /// Movements go with the product; sale items keep their snapshot.
    async fn delete(&mut self, user: Uuid, id: i64) -> Result<Option<Option<String>>, RepoError> {
        let mut store = self.store.lock().unwrap();
        let before = store.products.len();
        store.products.retain(|p| !(p.id == id && p.user == user));
        if store.products.len() == before {
            return Ok(None);
        }
        store.movements.retain(|m| m.product_id != id);
        for item in store.transactions.iter_mut().flat_map(|t| &mut t.items) {
            if item.product_id == Some(id) {
                item.product_id = None;
            }
        }
        Ok(Some(None))
    }

    async fn list(&mut self, _: Uuid, _: Option<&str>) -> Result<Vec<Product>, RepoError> {
        unimplemented!("not emulated")
    }

    async fn get(&mut self, _: Uuid, _: i64) -> Result<Option<Product>, RepoError> {
        unimplemented!("not emulated")
    }

    async fn lock_stock(&mut self, _: Uuid, _: i64) -> Result<Option<Decimal>, RepoError> {
        unimplemented!("not emulated")
    }

    async fn update_fields(&mut self, _: Uuid, _: i64, _: &ProductPatch) -> Result<(), RepoError> {
        unimplemented!("not emulated")
    }

    async fn set_photo_key(
        &mut self,
        _: Uuid,
        _: i64,
        _: &str,
    ) -> Result<Option<Option<String>>, RepoError> {
        unimplemented!("not emulated")
    }

    async fn clear_photo_key(
        &mut self,
        _: Uuid,
        _: i64,
    ) -> Result<Option<Option<String>>, RepoError> {
        unimplemented!("not emulated")
    }

    async fn list_movements(
        &mut self,
        _: i64,
        _: Option<(OffsetDateTime, i64)>,
        _: i64,
    ) -> Result<Vec<Movement>, RepoError> {
        unimplemented!("not emulated")
    }
}
