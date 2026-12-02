//! Catat: one Simpan saves a batch of typed lines atomically. Stock only
//! changes through movements (sale items and restock/adjustment steps), which
//! the database turns into stock.

use std::collections::{BTreeSet, HashMap};

use rust_decimal::prelude::ToPrimitive;
use thiserror::Error;
use uuid::Uuid;

use super::products::delete_object;
use crate::application::context::{Ctx, Forbidden};
use crate::application::ports::db::{Database, RepoError, Session};
use crate::application::ports::products::ProductRepo;
use crate::application::ports::storage::Storage;
use crate::application::ports::transactions::TransactionRepo;
use crate::domain::auth::Perm;
use crate::domain::catat::ops::{Batch, BatchInput, BatchInvalid, LineError, LineErrorKind, Op};
use crate::domain::catat::plan::{Plan, ProductRef, ProductSnapshot, Step, plan};
use crate::domain::products::{NewProduct, ProductInvalid};
use crate::domain::shared::names::name_key;
use crate::domain::shared::validation::non_negative_money;
use crate::domain::transactions::Transaction;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CatatError {
    #[error("forbidden")]
    Forbidden,
    #[error("invalid batch")]
    Invalid(BatchInvalid),
    #[error(transparent)]
    Product(#[from] ProductInvalid),
    #[error("not found")]
    NotFound,
    #[error(transparent)]
    Repo(#[from] RepoError),
}

impl From<Forbidden> for CatatError {
    fn from(_: Forbidden) -> Self {
        CatatError::Forbidden
    }
}

fn line_invalid(line_no: u32, kind: LineErrorKind) -> CatatError {
    CatatError::Invalid(BatchInvalid::Lines(vec![LineError::new(line_no, kind)]))
}

/// A product touched by a batch, with its stock now.
#[derive(Debug, PartialEq, Eq)]
pub struct ProductStock {
    pub id: i64,
    pub name: String,
    pub price: i64,
    pub stock: i64,
}

/// What a Simpan changed. `transaction` is `None` when there was no sale.
#[derive(Debug)]
pub struct Saved {
    pub transaction: Option<Transaction>,
    pub products_changed: Vec<ProductStock>,
    pub products_deleted: Vec<i64>,
}

/// The user's products among `ids` with their current stock, ordered by id.
/// Deleted products are simply absent.
async fn stocks(
    s: &mut impl ProductRepo,
    user: Uuid,
    ids: &[i64],
) -> Result<Vec<ProductStock>, RepoError> {
    let products = s.by_ids(user, ids).await?;
    Ok(products
        .into_iter()
        .map(|p| ProductStock {
            id: p.id,
            name: p.name,
            price: p.price,
            stock: p.stock.to_i64().unwrap_or_default(),
        })
        .collect())
}

/// The stored transaction for a retry, with its products' current stock.
async fn replay(
    s: &mut (impl ProductRepo + TransactionRepo),
    user: Uuid,
    client_uuid: Uuid,
) -> Result<Option<Saved>, RepoError> {
    let Some(t) = s.find_by_client_uuid(user, client_uuid).await? else {
        return Ok(None);
    };
    let ids: Vec<i64> = t.items.iter().filter_map(|i| i.product_id).collect();
    Ok(Some(Saved {
        products_changed: stocks(s, user, &ids).await?,
        products_deleted: Vec::new(),
        transaction: Some(t),
    }))
}

/// Saves the batch in one DB transaction. Returns whether it was stored now
/// (`false` is a retry that replays the stored one). Photos of deleted products
/// are removed from storage after the commit.
pub async fn save<D>(
    db: &D,
    storage: Option<&dyn Storage>,
    ctx: &Ctx,
    input: BatchInput,
) -> Result<(bool, Saved), CatatError>
where
    D: Database,
    D::Session: ProductRepo + TransactionRepo,
{
    ctx.require(Perm::TransactionCreate)?;
    let batch = Batch::new(input).map_err(CatatError::Invalid)?;
    if batch.ops.iter().any(|op| !matches!(op, Op::Sale { .. })) {
        ctx.require(Perm::ProductManage)?;
    }
    let user = ctx.actor.id;

    if let Some(saved) = replay(&mut db.session().await?, user, batch.client_uuid).await? {
        return Ok((false, saved));
    }

    let mut s = db.begin().await?;
    let products = s.lock_all(user).await?;
    let snapshot = products
        .into_iter()
        .map(|p| ProductSnapshot {
            id: p.id,
            name_key: name_key(&p.name),
            price: p.price,
            stock: p.stock,
            photo_key: p.photo_key,
        })
        .collect();
    let plan = match plan(&batch.ops, snapshot) {
        Ok(plan) => plan,
        Err(lines) => {
            drop(s);
            // A concurrent duplicate may have used up the stock this retry needs.
            if let Some(saved) = replay(&mut db.session().await?, user, batch.client_uuid).await? {
                return Ok((false, saved));
            }
            return Err(CatatError::Invalid(BatchInvalid::Lines(lines)));
        }
    };
    let Some((saved, photo_keys)) = execute(&mut s, user, &batch, plan).await? else {
        drop(s);
        // Lost the race on client_uuid: the winner's transaction is the answer.
        let saved = replay(&mut db.session().await?, user, batch.client_uuid).await?;
        let saved = saved.ok_or_else(|| RepoError::Other("replayed transaction missing".into()))?;
        return Ok((false, saved));
    };
    s.commit().await?;
    for key in photo_keys {
        delete_object(storage, Some(key)).await;
    }
    Ok((true, saved))
}

/// Runs the plan's steps in order inside the caller's transaction. Returns what
/// changed plus the photo keys of deleted products (delete those objects after
/// commit), or `None` when a concurrent request with the same `client_uuid`
/// already stored the transaction.
pub async fn execute(
    s: &mut (impl ProductRepo + TransactionRepo),
    user: Uuid,
    batch: &Batch,
    plan: Plan,
) -> Result<Option<(Saved, Vec<String>)>, CatatError> {
    let has_sale = plan.steps.iter().any(|s| matches!(s, Step::Sale { .. }));
    let transaction_id = if has_sale {
        let id = s
            .insert_transaction(
                user,
                batch.client_uuid,
                &batch.raw_text,
                plan.total,
                None,
                None,
            )
            .await?;
        match id {
            Some(id) => Some(id),
            None => return Ok(None),
        }
    } else {
        None
    };

    // line_no of a CreateProduct step -> the id it got.
    let mut created: HashMap<u32, i64> = HashMap::new();
    let mut touched: BTreeSet<i64> = BTreeSet::new();
    let mut deleted: Vec<i64> = Vec::new();
    let mut photo_keys: Vec<String> = Vec::new();
    let resolve = |created: &HashMap<u32, i64>, r: ProductRef| match r {
        ProductRef::Existing(id) => Ok(id),
        ProductRef::Created(line) => created
            .get(&line)
            .copied()
            .ok_or_else(|| RepoError::Other("created product missing".into())),
    };

    for step in plan.steps {
        let line_no = match &step {
            Step::Sale { line_no, .. }
            | Step::Restock { line_no, .. }
            | Step::AdjustDown { line_no, .. }
            | Step::SetPrice { line_no, .. }
            | Step::CreateProduct { line_no, .. }
            | Step::DeleteProduct { line_no, .. } => *line_no,
        };
        let result: Result<(), CatatError> = async {
            match step {
                Step::Sale {
                    product,
                    quantity,
                    unit_price,
                    ..
                } => {
                    let id = resolve(&created, product)?;
                    // has_sale is true, so the transaction exists.
                    let tid = transaction_id
                        .ok_or_else(|| RepoError::Other("sale without transaction".into()))?;
                    let line_no16 = i16::try_from(line_no)
                        .map_err(|_| line_invalid(line_no, LineErrorKind::LineNoTooLarge))?;
                    s.insert_item(user, tid, line_no16, id, quantity, unit_price)
                        .await?;
                    touched.insert(id);
                }
                Step::Restock {
                    product, quantity, ..
                } => {
                    let id = resolve(&created, product)?;
                    s.move_stock(id, quantity, "restock", None).await?;
                    touched.insert(id);
                }
                Step::AdjustDown {
                    product,
                    quantity,
                    note,
                    ..
                } => {
                    let id = resolve(&created, product)?;
                    s.move_stock(id, -quantity, "adjustment", note.as_deref())
                        .await?;
                    touched.insert(id);
                }
                Step::SetPrice { product, price, .. } => {
                    let id = resolve(&created, product)?;
                    non_negative_money("price", price).map_err(ProductInvalid::from)?;
                    if !s.set_price(user, id, price).await? {
                        return Err(CatatError::NotFound);
                    }
                    touched.insert(id);
                }
                Step::CreateProduct {
                    name, price, stock, ..
                } => {
                    let p = s
                        .create(user, &NewProduct::new(&name, price, stock)?)
                        .await?;
                    created.insert(line_no, p.id);
                    touched.insert(p.id);
                }
                Step::DeleteProduct { product, .. } => {
                    let id = resolve(&created, product)?;
                    let key = s
                        .delete(user, id)
                        .await?
                        .ok_or_else(|| RepoError::Other("deleted product missing".into()))?;
                    touched.remove(&id);
                    // A product made in this batch was never visible to the client.
                    if matches!(product, ProductRef::Existing(_)) {
                        deleted.push(id);
                    }
                    photo_keys.extend(key);
                }
            }
            Ok(())
        }
        .await;
        // Safety net: the planner already checked stock.
        result.map_err(|e| match e {
            CatatError::Repo(RepoError::StockNegative) => {
                line_invalid(line_no, LineErrorKind::StockInsufficient)
            }
            e => e,
        })?;
    }

    let transaction = match transaction_id {
        Some(_) => s.find_by_client_uuid(user, batch.client_uuid).await?,
        None => None,
    };
    let ids: Vec<i64> = touched.into_iter().collect();
    let products_changed = stocks(s, user, &ids).await?;
    Ok(Some((
        Saved {
            transaction,
            products_changed,
            products_deleted: deleted,
        },
        photo_keys,
    )))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rust_decimal::Decimal;

    use super::*;
    use crate::application::fakes::FakeDatabase;
    use crate::domain::auth::{Actor, Permissions};
    use crate::domain::catat::ops::OpInput;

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

    fn all(user: Uuid) -> Ctx {
        ctx(user, &[Perm::TransactionCreate, Perm::ProductManage])
    }

    fn sale(line_no: u32, product: &str, qty: i64) -> OpInput {
        OpInput::Sale {
            line_no,
            product: product.into(),
            quantity: Some(Decimal::from(qty)),
        }
    }

    fn input(uuid: Uuid, ops: Vec<OpInput>) -> BatchInput {
        BatchInput {
            client_uuid: uuid,
            raw_text: "kopi 2".into(),
            ops,
        }
    }

    async fn stock(db: &FakeDatabase, product: i64) -> Decimal {
        db.session().await.unwrap().stock_of(product).unwrap()
    }

    #[tokio::test]
    async fn a_sale_lowers_stock_at_the_server_price() {
        let (db, user) = (FakeDatabase::default(), Uuid::new_v4());
        let product = {
            let mut s = db.session().await.unwrap();
            s.add_product(user, "Kopi", 5000, 5)
        };
        let (created, saved) = save(
            &db,
            None,
            &all(user),
            input(Uuid::new_v4(), vec![sale(1, " KOPI ", 2)]),
        )
        .await
        .unwrap();
        assert!(created);
        let t = saved.transaction.unwrap();
        assert_eq!(t.total, 10_000);
        assert_eq!((t.items[0].unit_price, t.items[0].quantity), (5000, 2));
        assert_eq!(stock(&db, product).await, Decimal::from(3));
        let movements = db.session().await.unwrap().movements_of(product);
        assert_eq!(movements, [("sale", Decimal::from(-2))]);
        assert_eq!(
            saved.products_changed,
            [ProductStock {
                id: product,
                name: "Kopi".into(),
                price: 5000,
                stock: 3
            }]
        );
    }

    #[tokio::test]
    async fn a_product_created_in_the_batch_can_be_sold_in_it() {
        let (db, user) = (FakeDatabase::default(), Uuid::new_v4());
        let create = OpInput::CreateProduct {
            line_no: 1,
            name: "Es  Teh".into(),
            price: Some(Decimal::from(3000)),
            stock: Some(Decimal::from(5)),
        };
        let ops = vec![create, sale(2, "es teh", 2)];
        let (_, saved) = save(&db, None, &all(user), input(Uuid::new_v4(), ops))
            .await
            .unwrap();
        let t = saved.transaction.unwrap();
        assert_eq!(
            (t.total, t.items[0].product_name.as_str()),
            (6000, "Es Teh")
        );
        let id = saved.products_changed[0].id;
        assert_eq!(saved.products_changed[0].stock, 3);
        let movements = db.session().await.unwrap().movements_of(id);
        assert_eq!(
            movements,
            [("initial", Decimal::from(5)), ("sale", Decimal::from(-2))]
        );
    }

    #[tokio::test]
    async fn one_bad_line_writes_nothing_and_every_line_error_comes_back() {
        let (db, user) = (FakeDatabase::default(), Uuid::new_v4());
        let mut seed = db.session().await.unwrap();
        let product = seed.add_product(user, "Kopi", 5000, 1);
        let create = OpInput::CreateProduct {
            line_no: 1,
            name: "Gula".into(),
            price: Some(Decimal::from(1000)),
            stock: Some(Decimal::from(1)),
        };
        let ops = vec![
            create,
            sale(2, "kopi", 1),
            sale(3, "teh", 1),
            sale(4, "kopi", 1),
        ];
        let uuid = Uuid::new_v4();
        let err = save(&db, None, &all(user), input(uuid, ops))
            .await
            .unwrap_err();
        let CatatError::Invalid(BatchInvalid::Lines(lines)) = err else {
            panic!("expected line errors, got {err:?}");
        };
        let got: Vec<_> = lines.into_iter().map(|l| (l.line_no, l.kind)).collect();
        assert_eq!(
            got,
            [
                (3, LineErrorKind::ProductNotFound),
                (4, LineErrorKind::StockInsufficient)
            ]
        );
        assert_eq!(stock(&db, product).await, Decimal::ONE);
        let mut s = db.session().await.unwrap();
        assert!(s.movements_of(product).is_empty());
        assert!(s.find_by_client_uuid(user, uuid).await.unwrap().is_none());
        assert_eq!(
            s.lock_all(user).await.unwrap().len(),
            1,
            "Gula was not created"
        );
    }

    #[tokio::test]
    async fn a_retry_returns_the_stored_transaction() {
        let (db, user) = (FakeDatabase::default(), Uuid::new_v4());
        let product = db
            .session()
            .await
            .unwrap()
            .add_product(user, "Kopi", 5000, 5);
        let (uuid, ctx) = (Uuid::new_v4(), all(user));
        let ops = || vec![sale(1, "kopi", 2)];
        let (first, a) = save(&db, None, &ctx, input(uuid, ops())).await.unwrap();
        let (second, b) = save(&db, None, &ctx, input(uuid, ops())).await.unwrap();
        assert!(first && !second);
        assert_eq!(a.transaction.unwrap().id, b.transaction.unwrap().id);
        assert_eq!(b.products_changed[0].stock, 3);
        assert_eq!(stock(&db, product).await, Decimal::from(3));
    }

    #[tokio::test]
    async fn permissions_are_checked_before_anything_else() {
        let (db, user) = (FakeDatabase::default(), Uuid::new_v4());
        // 403 wins over an invalid batch.
        let err = save(&db, None, &ctx(user, &[]), input(Uuid::new_v4(), vec![]))
            .await
            .unwrap_err();
        assert_eq!(err, CatatError::Forbidden);

        // A non-sale line needs product.manage, even for a product that does not exist.
        let seller = ctx(user, &[Perm::TransactionCreate]);
        let restock = OpInput::Restock {
            line_no: 1,
            product: "kopi".into(),
            quantity: Some(Decimal::ONE),
        };
        let err = save(&db, None, &seller, input(Uuid::new_v4(), vec![restock]))
            .await
            .unwrap_err();
        assert_eq!(err, CatatError::Forbidden);

        // A sale gets past the checks and reaches the planner.
        let err = save(
            &db,
            None,
            &seller,
            input(Uuid::new_v4(), vec![sale(1, "kopi", 1)]),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, CatatError::Invalid(BatchInvalid::Lines(_))));
    }
}
