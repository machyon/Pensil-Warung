//! Transactions: what a sale looks like once stored, and the rule for a void
//! reason. Stock follows from items and voids through the database triggers.

use time::{Date, OffsetDateTime};

use super::shared::validation::{Validation, max_len};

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
}
