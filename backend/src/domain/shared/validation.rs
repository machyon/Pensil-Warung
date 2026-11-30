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
