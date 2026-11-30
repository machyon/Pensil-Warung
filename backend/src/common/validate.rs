//! Thin `AppError` wrappers over `domain::shared::validation`, for modules that
//! have not moved yet. Messages are Indonesian; `details.field` names the field.

use rust_decimal::Decimal;

use crate::domain::shared::validation as v;
use crate::error::AppError;

/// Request DTOs implement this and handlers call it right after extraction.
pub trait Validate {
    fn validate(&self) -> Result<(), AppError>;
}

/// Trims the value and rejects it if nothing is left.
pub fn trim_required(field: &'static str, value: &str) -> Result<String, AppError> {
    Ok(v::trim_required(field, value)?)
}

/// Rejects values longer than `max` characters (not bytes).
pub fn max_len(field: &'static str, value: &str, max: usize) -> Result<(), AppError> {
    Ok(v::max_len(field, value, max)?)
}

pub use crate::domain::shared::validation::MAX_QUANTITY;

/// A quantity must be a whole number greater than zero, at most [`MAX_QUANTITY`].
pub fn whole_quantity(field: &'static str, value: Decimal) -> Result<(), AppError> {
    Ok(v::whole_quantity(field, value)?)
}

/// Money in whole rupiah must not be negative.
pub fn non_negative_money(field: &'static str, value: i64) -> Result<(), AppError> {
    Ok(v::non_negative_money(field, value)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use std::str::FromStr;

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).expect("decimal")
    }

    #[test]
    fn trim_required_trims_and_rejects_blank() {
        assert_eq!(trim_required("nama", "  nasi  ").unwrap(), "nasi");
        let err = trim_required("nama", "   ").unwrap_err();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert!(trim_required("nama", "").is_err());
    }

    #[test]
    fn max_len_counts_chars_not_bytes() {
        assert!(max_len("nama", "ééééé", 5).is_ok());
        assert!(max_len("nama", "éééééé", 5).is_err());
        assert!(max_len("nama", "", 0).is_ok());
    }

    #[test]
    fn whole_quantity_rejects_fractions_and_non_positive() {
        assert!(whole_quantity("jumlah", dec("2")).is_ok());
        assert!(whole_quantity("jumlah", dec("2.0")).is_ok());
        assert!(whole_quantity("jumlah", dec("2.5")).is_err());
        assert!(whole_quantity("jumlah", dec("0")).is_err());
        assert!(whole_quantity("jumlah", dec("-1")).is_err());
        assert!(whole_quantity("jumlah", dec("999999999")).is_ok());
        assert!(whole_quantity("jumlah", dec("1000000000")).is_err());
    }

    #[test]
    fn non_negative_money_allows_zero() {
        assert!(non_negative_money("harga", 0).is_ok());
        assert!(non_negative_money("harga", 15_000).is_ok());
        assert!(non_negative_money("harga", -1).is_err());
    }
}
