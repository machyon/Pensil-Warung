//! Products: entities and the rules for creating and changing one. Stock is
//! never set directly; a change of stock is a movement (see `stock_movement`).

use std::collections::HashSet;

use rust_decimal::Decimal;
use thiserror::Error;
use time::OffsetDateTime;

use super::shared::names::{name_key, normalize_product_name};
use super::shared::validation::{Validation, ValidationKind, max_len, non_negative_money};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub id: i64,
    pub name: String,
    pub price: i64,
    pub stock: Decimal,
    pub photo_key: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

/// One line of a product's stock ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movement {
    pub id: i64,
    pub reason: String,
    pub delta: Decimal,
    pub stock_after: Decimal,
    pub note: Option<String>,
    pub created_at: OffsetDateTime,
    pub transaction_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProductInvalid {
    #[error("name must be 1-60 characters")]
    Name,
    #[error("invalid {}", .0.field)]
    Field(Validation),
    #[error("note only goes with stock")]
    NoteWithoutStock,
    #[error("patch has no fields")]
    NothingToUpdate,
    #[error("a batch holds 1-50 products")]
    BatchSize,
    /// The item at this index repeats the name of an earlier one.
    #[error("duplicate name in batch at {0}")]
    DuplicateName(usize),
}

impl From<Validation> for ProductInvalid {
    fn from(v: Validation) -> Self {
        ProductInvalid::Field(v)
    }
}

/// Unvalidated input to create a product.
#[derive(Debug, Clone)]
pub struct NewProductInput {
    pub name: String,
    pub price: i64,
    pub stock: i64,
}

/// A validated new product: normalized name, price >= 0, stock >= 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProduct {
    pub name: String,
    pub price: i64,
    pub stock: Decimal,
}

impl NewProduct {
    pub fn new(name: &str, price: i64, stock: i64) -> Result<Self, ProductInvalid> {
        let name = normalize_product_name(name);
        if name.is_empty() || name.chars().count() > 60 {
            return Err(ProductInvalid::Name);
        }
        non_negative_money("price", price)?;
        if stock < 0 {
            return Err(Validation {
                field: "stock",
                kind: ValidationKind::Negative,
            }
            .into());
        }
        Ok(NewProduct {
            name,
            price,
            stock: Decimal::from(stock),
        })
    }

    /// 1 to 50 products, each valid, with no name used twice (ignoring case and spaces).
    pub fn batch(inputs: &[NewProductInput]) -> Result<Vec<Self>, ProductInvalid> {
        if !(1..=50).contains(&inputs.len()) {
            return Err(ProductInvalid::BatchSize);
        }
        let new: Vec<Self> = inputs
            .iter()
            .map(|i| Self::new(&i.name, i.price, i.stock))
            .collect::<Result<_, _>>()?;
        let mut seen = HashSet::new();
        for (index, item) in new.iter().enumerate() {
            if !seen.insert(name_key(&item.name)) {
                return Err(ProductInvalid::DuplicateName(index));
            }
        }
        Ok(new)
    }
}

/// A movement note: trimmed, blank is none, at most 200 characters.
pub fn clean_note(note: Option<&str>) -> Result<Option<String>, Validation> {
    let note = note.map(str::trim).filter(|n| !n.is_empty());
    if let Some(n) = note {
        max_len("note", n, 200)?;
    }
    Ok(note.map(str::to_owned))
}

/// Unvalidated PATCH. `stock` is the new absolute stock.
#[derive(Debug, Clone, Default)]
pub struct ProductPatchInput {
    pub name: Option<String>,
    pub price: Option<i64>,
    pub stock: Option<i64>,
    pub note: Option<String>,
}

/// A validated PATCH: at least one field, normalized name, `note` only with `stock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductPatch {
    pub name: Option<String>,
    pub price: Option<i64>,
    pub stock: Option<Decimal>,
    pub note: Option<String>,
}

impl ProductPatch {
    pub fn new(input: ProductPatchInput) -> Result<Self, ProductInvalid> {
        let ProductPatchInput {
            name,
            price,
            stock,
            note,
        } = input;
        if name.is_none() && price.is_none() && stock.is_none() && note.is_none() {
            return Err(ProductInvalid::NothingToUpdate);
        }
        if note.is_some() && stock.is_none() {
            return Err(ProductInvalid::NoteWithoutStock);
        }
        // Reuse the create rules; the placeholders for omitted fields always pass.
        let checked = NewProduct::new(
            name.as_deref().unwrap_or("x"),
            price.unwrap_or(0),
            stock.unwrap_or(0),
        )?;
        let note = clean_note(note.as_deref())?;
        Ok(ProductPatch {
            name: name.map(|_| checked.name),
            price,
            stock: stock.map(|_| checked.stock),
            note,
        })
    }

    /// The movement that takes stock from `current` to the patched value, as
    /// `(delta, reason)`. `None` when stock is not patched or does not change.
    pub fn stock_movement(&self, current: Decimal) -> Option<(Decimal, &'static str)> {
        let delta = self.stock? - current;
        match delta {
            d if d.is_zero() => None,
            d if d > Decimal::ZERO => Some((d, "restock")),
            d => Some((d, "adjustment")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(
        name: Option<&str>,
        price: Option<i64>,
        stock: Option<i64>,
        note: Option<&str>,
    ) -> Result<ProductPatch, ProductInvalid> {
        ProductPatch::new(ProductPatchInput {
            name: name.map(str::to_owned),
            price,
            stock,
            note: note.map(str::to_owned),
        })
    }

    #[test]
    fn new_product_normalizes_and_validates() {
        let p = NewProduct::new("  Nasi   Goreng ", 15000, 3).unwrap();
        assert_eq!(p.name, "Nasi Goreng");
        assert_eq!(p.stock, Decimal::from(3));
        assert!(NewProduct::new("   ", 1, 0).is_err());
        assert!(NewProduct::new(&"a".repeat(61), 1, 0).is_err());
        assert!(NewProduct::new(&"a".repeat(60), 0, 0).is_ok());
        assert!(NewProduct::new("x", -1, 0).is_err());
        assert!(NewProduct::new("x", 1, -1).is_err());
    }

    #[test]
    fn patch_rules() {
        assert!(patch(None, None, None, None).is_err());
        assert!(patch(None, None, None, Some("n")).is_err());
        assert!(patch(Some(" "), None, None, None).is_err());
        assert!(patch(None, Some(-1), None, None).is_err());
        assert!(patch(None, None, Some(-1), None).is_err());
        assert!(patch(None, None, Some(1), Some(&"a".repeat(201))).is_err());
        let p = patch(Some(" A  b "), None, Some(2), Some(" ok ")).unwrap();
        assert_eq!(p.name.as_deref(), Some("A b"));
        assert_eq!(p.note.as_deref(), Some("ok"));
    }

    #[test]
    fn stock_movement_is_the_difference() {
        let p = patch(None, None, Some(5), None).unwrap();
        assert_eq!(
            p.stock_movement(Decimal::from(2)),
            Some((Decimal::from(3), "restock"))
        );
        assert_eq!(
            p.stock_movement(Decimal::from(9)),
            Some((Decimal::from(-4), "adjustment"))
        );
        assert_eq!(p.stock_movement(Decimal::from(5)), None);
        assert_eq!(
            patch(Some("a"), None, None, None)
                .unwrap()
                .stock_movement(Decimal::ONE),
            None
        );
    }

    #[test]
    fn batch_size_and_duplicates() {
        let item = |name: &str| NewProductInput {
            name: name.to_owned(),
            price: 1,
            stock: 0,
        };
        assert_eq!(NewProduct::batch(&[]), Err(ProductInvalid::BatchSize));
        assert_eq!(
            NewProduct::batch(&vec![item("a"); 51]),
            Err(ProductInvalid::BatchSize)
        );
        assert_eq!(
            NewProduct::batch(&[item("Es Teh"), item("x"), item(" es  TEH")]),
            Err(ProductInvalid::DuplicateName(2))
        );
        assert_eq!(NewProduct::batch(&[item("a"), item("b")]).unwrap().len(), 2);
    }
}
