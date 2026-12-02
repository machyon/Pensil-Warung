//! Field-level validation failure, shared by every feature's rules.

use rust_decimal::Decimal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validation {
    pub field: &'static str,
    pub kind: ValidationKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationKind {
    Blank,
    TooLong {
        max: usize,
    },
    NotWhole,
    Negative,
    /// A quantity of zero or less.
    NotPositive,
    TooBig {
        max: i64,
    },
}

/// Trims the value and rejects it if nothing is left.
pub fn trim_required(field: &'static str, value: &str) -> Result<String, Validation> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(Validation {
            field,
            kind: ValidationKind::Blank,
        });
    }
    Ok(trimmed.to_owned())
}

/// Rejects values longer than `max` characters (not bytes).
pub fn max_len(field: &'static str, value: &str, max: usize) -> Result<(), Validation> {
    if value.chars().count() > max {
        return Err(Validation {
            field,
            kind: ValidationKind::TooLong { max },
        });
    }
    Ok(())
}

/// Largest quantity accepted in one line.
pub const MAX_QUANTITY: i64 = 999_999_999;

/// A quantity must be a whole number greater than zero, at most [`MAX_QUANTITY`].
pub fn whole_quantity(field: &'static str, value: Decimal) -> Result<(), Validation> {
    let fail = |kind| Err(Validation { field, kind });
    if value <= Decimal::ZERO {
        return fail(ValidationKind::NotPositive);
    }
    if !value.fract().is_zero() {
        return fail(ValidationKind::NotWhole);
    }
    if value > Decimal::from(MAX_QUANTITY) {
        return fail(ValidationKind::TooBig { max: MAX_QUANTITY });
    }
    Ok(())
}

/// Money in whole rupiah must not be negative.
pub fn non_negative_money(field: &'static str, value: i64) -> Result<(), Validation> {
    if value < 0 {
        return Err(Validation {
            field,
            kind: ValidationKind::Negative,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_report_field_and_kind() {
        let kind = |r: Result<(), Validation>| r.unwrap_err().kind;
        assert_eq!(trim_required("n", "  a ").unwrap(), "a");
        assert_eq!(
            kind(trim_required("n", " ").map(|_| ())),
            ValidationKind::Blank
        );
        assert_eq!(
            kind(max_len("n", "éé", 1)),
            ValidationKind::TooLong { max: 1 }
        );
        assert_eq!(
            kind(whole_quantity("q", Decimal::ZERO)),
            ValidationKind::NotPositive
        );
        assert_eq!(
            kind(whole_quantity("q", Decimal::new(25, 1))),
            ValidationKind::NotWhole
        );
        assert_eq!(
            kind(whole_quantity("q", Decimal::from(MAX_QUANTITY + 1))),
            ValidationKind::TooBig { max: MAX_QUANTITY }
        );
        assert!(whole_quantity("q", Decimal::from(MAX_QUANTITY)).is_ok());
        assert_eq!(kind(non_negative_money("p", -1)), ValidationKind::Negative);
        assert!(non_negative_money("p", 0).is_ok());
    }
}
