//! Field-level validation failure, shared by every feature's rules.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validation {
    pub field: &'static str,
    pub kind: ValidationKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationKind {
    Blank,
    TooLong { max: usize },
    NotWhole,
    Negative,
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
