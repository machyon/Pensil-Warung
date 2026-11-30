//! `/transactions` JSON shapes. Quantities are whole numbers in v1, so they go
//! out as plain integers; money is whole rupiah.

use serde::Serialize;

use super::products::rfc3339;
use crate::application::ports::paging::Cursor;
use crate::domain::transactions::{
    DaySummary, HistoryEntry, Transaction, TransactionItem, TransactionListItem,
};

/// Items named in a list row's `summary` before " +N lainnya".
const SUMMARY_ITEMS: usize = 3;

/// "Nasi goreng 2, Es teh manis 3", then " +N lainnya" past three items.
fn summary(items: &[(String, i64)]) -> String {
    let mut s = items
        .iter()
        .take(SUMMARY_ITEMS)
        .map(|(name, qty)| format!("{name} {qty}"))
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > SUMMARY_ITEMS {
        s.push_str(&format!(" +{} lainnya", items.len() - SUMMARY_ITEMS));
    }
    s
}

#[derive(Serialize)]
pub struct ItemResponse {
    pub id: i64,
    pub line_no: i16,
    /// `null` once the product was deleted.
    pub product_id: Option<i64>,
    pub product_name: String,
    pub unit_price: i64,
    pub quantity: i64,
    pub line_total: i64,
}

impl From<TransactionItem> for ItemResponse {
    fn from(i: TransactionItem) -> Self {
        ItemResponse {
            id: i.id,
            line_no: i.line_no,
            product_id: i.product_id,
            product_name: i.product_name,
            unit_price: i.unit_price,
            quantity: i.quantity,
            line_total: i.line_total,
        }
    }
}

/// An older version of a revised sale.
#[derive(Serialize)]
pub struct HistoryResponse {
    pub id: i64,
    pub raw_text: String,
    pub total: i64,
    pub occurred_at: String,
    /// When the next version replaced this one (its `voided_at`).
    pub revised_at: Option<String>,
    pub items: Vec<ItemResponse>,
}

impl From<HistoryEntry> for HistoryResponse {
    fn from(h: HistoryEntry) -> Self {
        HistoryResponse {
            id: h.id,
            raw_text: h.raw_text,
            total: h.total,
            occurred_at: rfc3339(h.occurred_at),
            revised_at: h.revised_at.map(rfc3339),
            items: h.items.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Serialize)]
pub struct TransactionResponse {
    pub id: i64,
    pub raw_text: String,
    pub total: i64,
    pub status: String,
    pub occurred_at: String,
    pub voided_at: Option<String>,
    pub void_reason: Option<String>,
    pub replaces_id: Option<i64>,
    /// Set on a replaced row; a cancelled row has `status: "voided"` and `null` here.
    pub replaced_by_id: Option<i64>,
    /// Older versions, newest first. Empty when never revised.
    pub history: Vec<HistoryResponse>,
    pub items: Vec<ItemResponse>,
}

impl From<Transaction> for TransactionResponse {
    fn from(t: Transaction) -> Self {
        TransactionResponse {
            id: t.id,
            raw_text: t.raw_text,
            total: t.total,
            status: t.status.as_str().to_owned(),
            occurred_at: rfc3339(t.occurred_at),
            voided_at: t.voided_at.map(rfc3339),
            void_reason: t.void_reason,
            replaces_id: t.replaces_id,
            replaced_by_id: t.replaced_by_id,
            history: t.history.into_iter().map(Into::into).collect(),
            items: t.items.into_iter().map(Into::into).collect(),
        }
    }
}

/// One row of the day list.
#[derive(Serialize)]
pub struct ListItemResponse {
    pub id: i64,
    pub occurred_at: String,
    pub total: i64,
    pub status: String,
    pub item_count: i64,
    pub summary: String,
    #[serde(skip)]
    pub cursor: Cursor,
}

impl From<TransactionListItem> for ListItemResponse {
    fn from(t: TransactionListItem) -> Self {
        ListItemResponse {
            id: t.id,
            occurred_at: rfc3339(t.occurred_at),
            total: t.total,
            status: t.status.as_str().to_owned(),
            item_count: t.lines.len() as i64,
            summary: summary(&t.lines),
            cursor: Cursor {
                occurred_at: t.occurred_at,
                id: t.id,
            },
        }
    }
}

/// Completed sales of the listed day.
#[derive(Serialize)]
pub struct DayResponse {
    pub date: String,
    pub transaction_count: i64,
    pub revenue: i64,
}

impl From<DaySummary> for DayResponse {
    fn from(d: DaySummary) -> Self {
        DayResponse {
            date: d.date.to_string(),
            transaction_count: d.transaction_count,
            revenue: d.revenue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::summary;

    fn items(n: usize) -> Vec<(String, i64)> {
        (1..=n).map(|i| (format!("Produk {i}"), i as i64)).collect()
    }

    #[test]
    fn summary_lists_three_then_counts_the_rest() {
        assert_eq!(summary(&[]), "");
        assert_eq!(summary(&items(1)), "Produk 1 1");
        assert_eq!(summary(&items(3)), "Produk 1 1, Produk 2 2, Produk 3 3");
        assert_eq!(
            summary(&items(5)),
            "Produk 1 1, Produk 2 2, Produk 3 3 +2 lainnya"
        );
    }
}
