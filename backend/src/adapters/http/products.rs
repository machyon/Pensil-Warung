//! `/products` endpoints. Every route needs `product.manage` and only sees
//! the caller's own products.

use serde_json::json;

use super::error::{AppError, ErrorCode};
use crate::domain::products::ProductInvalid;

/// 409 `name_taken` for the item at `index` of a bulk request.
fn name_taken(index: usize) -> AppError {
    AppError::new(ErrorCode::NameTaken).with_details(json!({ "index": index }))
}

impl From<ProductInvalid> for AppError {
    fn from(err: ProductInvalid) -> Self {
        match err {
            ProductInvalid::Name => {
                AppError::validation(ErrorCode::InvalidName, "name", "Nama produk 1-60 karakter.")
            }
            ProductInvalid::Field(v) => v.into(),
            ProductInvalid::NoteWithoutStock => AppError::validation(
                ErrorCode::InvalidValue,
                "note",
                "note hanya bisa dikirim bersama stock.",
            ),
            ProductInvalid::NothingToUpdate => AppError::new(ErrorCode::NothingToUpdate),
            ProductInvalid::BatchSize => {
                AppError::validation(ErrorCode::InvalidValue, "items", "items harus 1-50 produk.")
            }
            ProductInvalid::DuplicateName(index) => name_taken(index),
        }
    }
}
