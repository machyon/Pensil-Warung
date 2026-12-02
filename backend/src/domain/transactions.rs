//! Transactions: what a sale looks like once stored, and the rule for a void
//! reason. Stock follows from items and voids through the database triggers.

use std::collections::{HashMap, HashSet};

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use time::{Date, OffsetDateTime};

use super::products::Product;
use super::shared::money::line_total;
use super::shared::validation::{Validation, max_len, whole_quantity};

/// Longest void reason, in characters.
pub const MAX_REASON: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionStatus {
    Completed,
    Voided,
}

impl TransactionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TransactionStatus::Completed => "completed",
            TransactionStatus::Voided => "voided",
        }
    }
}

/// One line of a sale: a snapshot of the product at the time. Quantities are
/// whole numbers in v1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionItem {
    pub id: i64,
    pub line_no: i16,
    /// `None` once the product was deleted.
    pub product_id: Option<i64>,
    pub product_name: String,
    pub unit_price: i64,
    pub quantity: i64,
    pub line_total: i64,
}

/// An older version of a revised sale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub id: i64,
    pub raw_text: String,
    pub total: i64,
    pub occurred_at: OffsetDateTime,
    /// When the next version replaced this one (its `voided_at`).
    pub revised_at: Option<OffsetDateTime>,
    pub items: Vec<TransactionItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub id: i64,
    pub raw_text: String,
    pub total: i64,
    pub status: TransactionStatus,
    pub occurred_at: OffsetDateTime,
    pub voided_at: Option<OffsetDateTime>,
    pub void_reason: Option<String>,
    pub replaces_id: Option<i64>,
    /// Set on a replaced row; a cancelled row is voided and has `None` here.
    pub replaced_by_id: Option<i64>,
    /// Older versions, newest first. Empty when never revised.
    pub history: Vec<HistoryEntry>,
    pub items: Vec<TransactionItem>,
}

/// One row of the day list: the item names and quantities, in line order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionListItem {
    pub id: i64,
    pub occurred_at: OffsetDateTime,
    pub total: i64,
    pub status: TransactionStatus,
    pub lines: Vec<(String, i64)>,
}

/// Completed sales of one day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaySummary {
    pub date: Date,
    pub transaction_count: i64,
    pub revenue: i64,
}

/// A void reason: trimmed, `None` when blank, at most [`MAX_REASON`] characters.
pub fn void_reason(raw: Option<&str>) -> Result<Option<String>, Validation> {
    let reason = raw.map(str::trim).filter(|r| !r.is_empty());
    if let Some(r) = reason {
        max_len("reason", r, MAX_REASON)?;
    }
    Ok(reason.map(str::to_owned))
}

/// Most lines a revision may carry.
pub const MAX_REVISE_ITEMS: usize = 200;

/// One requested line of a revision: `item_id` keeps an old item, `product_id`
/// adds a new one. `quantity` is `None` when it is not a representable number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviseLine {
    pub item_id: Option<i64>,
    pub product_id: Option<i64>,
    pub quantity: Option<Decimal>,
}

/// A revision request that is malformed as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviseShape {
    /// Not 1 to [`MAX_REVISE_ITEMS`] lines.
    ItemCount,
    /// A line with both or neither of `item_id` and `product_id`.
    ItemRef,
}

pub fn revise_shape(lines: &[ReviseLine]) -> Result<(), ReviseShape> {
    if lines.is_empty() || lines.len() > MAX_REVISE_ITEMS {
        return Err(ReviseShape::ItemCount);
    }
    if lines
        .iter()
        .any(|l| l.item_id.is_some() == l.product_id.is_some())
    {
        return Err(ReviseShape::ItemRef);
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineProblem {
    /// The `item_id` is not on the sale (or is repeated).
    ItemNotFound,
    ProductNotFound,
    /// `None`: not a number we can hold.
    InvalidQuantity(Option<Validation>),
    StockInsufficient,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIssue {
    pub line_no: u32,
    pub problem: LineProblem,
}

/// Every problem found in a revision, ordered by line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviseInvalid {
    pub lines: Vec<LineIssue>,
}

/// A line of the new sale, resolved to its snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewLine {
    pub line_no: u32,
    pub product_id: Option<i64>,
    pub name: String,
    pub unit_price: i64,
    pub quantity: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision {
    pub lines: Vec<NewLine>,
    pub total: i64,
    pub raw_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviseRefused {
    Invalid(ReviseInvalid),
    /// Only kept items, all with their old quantity.
    NoChanges,
    TotalOverflow,
}

/// Ids of the products the old or the new sale touches, sorted, to lock in order.
pub fn revise_product_ids(old: &Transaction, lines: &[ReviseLine]) -> Vec<i64> {
    let mut ids: Vec<i64> = old
        .items
        .iter()
        .filter_map(|i| i.product_id)
        .chain(lines.iter().filter_map(|l| l.product_id))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

fn quantity_problem(q: Option<Decimal>) -> Result<Decimal, LineProblem> {
    let d = q.ok_or(LineProblem::InvalidQuantity(None))?;
    whole_quantity("Jumlah", d).map_err(|v| LineProblem::InvalidQuantity(Some(v)))?;
    Ok(d)
}

/// Resolves a revision of `old` against the (locked) `products`, collecting
/// every line problem before failing. Stock is judged as if `old` were voided
/// first: stock + old qty - new qty.
pub fn plan_revision(
    old: &Transaction,
    products: &[Product],
    lines: &[ReviseLine],
) -> Result<Revision, ReviseRefused> {
    let old_items: HashMap<i64, &TransactionItem> = old.items.iter().map(|i| (i.id, i)).collect();
    let products: HashMap<i64, &Product> = products.iter().map(|p| (p.id, p)).collect();

    let mut issues: Vec<LineIssue> = Vec::new();
    let mut new: Vec<NewLine> = Vec::new();
    let mut seen: HashSet<i64> = HashSet::new();
    for (i, l) in lines.iter().enumerate() {
        let line_no = i as u32 + 1;
        let quantity = quantity_problem(l.quantity);
        let snapshot = match (l.item_id, l.product_id) {
            (Some(item_id), _) => match old_items.get(&item_id) {
                Some(o) if seen.insert(item_id) => {
                    Ok((o.product_id, o.product_name.clone(), o.unit_price))
                }
                _ => Err(LineProblem::ItemNotFound),
            },
            (None, Some(pid)) => match products.get(&pid) {
                Some(p) => Ok((Some(pid), p.name.clone(), p.price)),
                None => Err(LineProblem::ProductNotFound),
            },
            (None, None) => unreachable!("checked by revise_shape"),
        };
        match (snapshot, quantity) {
            (Ok((product_id, name, unit_price)), Ok(quantity)) => new.push(NewLine {
                line_no,
                product_id,
                name,
                unit_price,
                quantity,
            }),
            (s, q) => {
                let problems = s.err().into_iter().chain(q.err());
                issues.extend(problems.map(|problem| LineIssue { line_no, problem }));
            }
        }
    }

    let mut left: HashMap<i64, Decimal> = products.values().map(|p| (p.id, p.stock)).collect();
    for o in &old.items {
        if let Some(pid) = o.product_id {
            *left.entry(pid).or_default() += Decimal::from(o.quantity);
        }
    }
    for l in &new {
        if let Some(pid) = l.product_id {
            *left.entry(pid).or_default() -= l.quantity;
        }
    }
    for l in &new {
        if l.product_id.is_some_and(|pid| left[&pid] < Decimal::ZERO) {
            issues.push(LineIssue {
                line_no: l.line_no,
                problem: LineProblem::StockInsufficient,
            });
        }
    }
    if !issues.is_empty() {
        issues.sort_by_key(|e| e.line_no);
        return Err(ReviseRefused::Invalid(ReviseInvalid { lines: issues }));
    }

    // Only kept items with unchanged quantities (order aside): nothing to do.
    let unchanged = lines.iter().all(|l| l.item_id.is_some())
        && new.len() == old_items.len()
        && lines.iter().zip(&new).all(|(l, n)| {
            l.item_id
                .and_then(|i| old_items.get(&i))
                .is_some_and(|o| Decimal::from(o.quantity) == n.quantity)
        });
    if unchanged {
        return Err(ReviseRefused::NoChanges);
    }

    let total = new.iter().try_fold(0i64, |sum, l| {
        sum.checked_add(line_total(l.quantity, l.unit_price)?)
    });
    let total = total.ok_or(ReviseRefused::TotalOverflow)?;
    let raw_text = new
        .iter()
        .map(|l| format!("{} {}", l.name, l.quantity.to_i64().unwrap_or_default()))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Revision {
        lines: new,
        total,
        raw_text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shared::validation::ValidationKind;

    #[test]
    fn void_reason_is_trimmed_and_bounded() {
        assert_eq!(void_reason(None), Ok(None));
        assert_eq!(void_reason(Some("  \n ")), Ok(None));
        assert_eq!(void_reason(Some(" salah ")), Ok(Some("salah".into())));
        assert_eq!(
            void_reason(Some(&"a".repeat(200))).unwrap().unwrap().len(),
            200
        );
        assert_eq!(
            void_reason(Some(&"a".repeat(201))).unwrap_err().kind,
            ValidationKind::TooLong { max: 200 }
        );
    }

    fn item(id: i64, product: i64, price: i64, quantity: i64) -> TransactionItem {
        TransactionItem {
            id,
            line_no: id as i16,
            product_id: Some(product),
            product_name: format!("P{product}"),
            unit_price: price,
            quantity,
            line_total: price * quantity,
        }
    }

    fn sale(items: Vec<TransactionItem>) -> Transaction {
        let at = time::macros::datetime!(2026-11-17 03:00 UTC);
        Transaction {
            id: 1,
            raw_text: String::new(),
            total: 0,
            status: TransactionStatus::Completed,
            occurred_at: at,
            voided_at: None,
            void_reason: None,
            replaces_id: None,
            replaced_by_id: None,
            history: Vec::new(),
            items,
        }
    }

    fn product(id: i64, price: i64, stock: i64) -> Product {
        let at = time::macros::datetime!(2026-11-17 03:00 UTC);
        Product {
            id,
            name: format!("P{id}"),
            price,
            stock: Decimal::from(stock),
            photo_key: None,
            created_at: at,
            updated_at: at,
        }
    }

    fn keep(item_id: i64, q: i64) -> ReviseLine {
        ReviseLine {
            item_id: Some(item_id),
            product_id: None,
            quantity: Some(Decimal::from(q)),
        }
    }

    fn add(product_id: i64, q: i64) -> ReviseLine {
        ReviseLine {
            item_id: None,
            product_id: Some(product_id),
            quantity: Some(Decimal::from(q)),
        }
    }

    #[test]
    fn revise_shape_checks_count_then_references() {
        assert_eq!(revise_shape(&[]), Err(ReviseShape::ItemCount));
        assert_eq!(
            revise_shape(&vec![keep(1, 1); 201]),
            Err(ReviseShape::ItemCount)
        );
        let both = ReviseLine {
            item_id: Some(1),
            product_id: Some(1),
            quantity: None,
        };
        assert_eq!(revise_shape(&[both]), Err(ReviseShape::ItemRef));
        assert_eq!(revise_shape(&[keep(1, 1), add(2, 1)]), Ok(()));
    }

    #[test]
    fn plan_keeps_snapshot_price_and_uses_current_price_for_added() {
        let old = sale(vec![item(10, 1, 5000, 2)]);
        let products = [product(1, 9000, 3), product(2, 2000, 5)];
        let r = plan_revision(&old, &products, &[keep(10, 3), add(2, 2)]).unwrap();
        assert_eq!(r.total, 5000 * 3 + 2000 * 2);
        assert_eq!(r.raw_text, "P1 3\nP2 2");
        assert_eq!(r.lines[0].unit_price, 5000);
        assert_eq!(r.lines[1].unit_price, 2000);
    }

    #[test]
    fn plan_counts_the_old_quantity_back_into_stock() {
        let old = sale(vec![item(10, 1, 5000, 2)]);
        // stock 1 + old 2 = 3 available
        let ok = plan_revision(&old, &[product(1, 5000, 1)], &[keep(10, 3)]);
        assert!(ok.is_ok());
        let err = plan_revision(&old, &[product(1, 5000, 1)], &[keep(10, 4)]).unwrap_err();
        let issue = LineIssue {
            line_no: 1,
            problem: LineProblem::StockInsufficient,
        };
        assert_eq!(
            err,
            ReviseRefused::Invalid(ReviseInvalid { lines: vec![issue] })
        );
    }

    #[test]
    fn plan_reports_line_problems_in_line_order() {
        let old = sale(vec![item(10, 1, 5000, 2)]);
        let bad_q = ReviseLine {
            quantity: None,
            ..add(9, 1)
        };
        let lines = [keep(10, 1), keep(10, 1), bad_q, keep(77, 1)];
        let Err(ReviseRefused::Invalid(inv)) = plan_revision(&old, &[product(1, 1, 9)], &lines)
        else {
            panic!("expected invalid");
        };
        let got: Vec<(u32, LineProblem)> = inv
            .lines
            .into_iter()
            .map(|i| (i.line_no, i.problem))
            .collect();
        assert_eq!(
            got,
            [
                (2, LineProblem::ItemNotFound),
                (3, LineProblem::ProductNotFound),
                (3, LineProblem::InvalidQuantity(None)),
                (4, LineProblem::ItemNotFound),
            ]
        );
    }

    #[test]
    fn plan_refuses_unchanged_kept_items() {
        let old = sale(vec![item(10, 1, 5000, 2), item(11, 2, 100, 1)]);
        let products = [product(1, 5000, 1), product(2, 100, 1)];
        let same = [keep(11, 1), keep(10, 2)];
        assert_eq!(
            plan_revision(&old, &products, &same),
            Err(ReviseRefused::NoChanges)
        );
        assert!(plan_revision(&old, &products, &[keep(10, 2)]).is_ok());
    }
}
