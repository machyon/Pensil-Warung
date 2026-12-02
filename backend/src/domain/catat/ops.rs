//! The lines of a Catat batch and their validation. Numbers arrive as
//! `Option<Decimal>` (`None` when the client sent one we cannot hold, such as
//! `1e30`), so `2.5` or `1e30` is a per-line error instead of a bad body.

use std::collections::HashSet;

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use uuid::Uuid;

use crate::domain::products::clean_note;
use crate::domain::shared::names::{name_key, normalize_product_name};
use crate::domain::shared::validation::{MAX_QUANTITY, Validation, whole_quantity};

const MAX_OPS: usize = 200;
const MAX_RAW_TEXT_CHARS: usize = 20_000;
const MAX_NAME_CHARS: usize = 60;

/// One line as sent by the client, not yet checked.
#[derive(Debug, Clone, PartialEq)]
pub enum OpInput {
    Sale {
        line_no: u32,
        product: String,
        quantity: Option<Decimal>,
    },
    Restock {
        line_no: u32,
        product: String,
        quantity: Option<Decimal>,
    },
    AdjustDown {
        line_no: u32,
        product: String,
        quantity: Option<Decimal>,
        note: Option<String>,
    },
    SetPrice {
        line_no: u32,
        product: String,
        price: Option<Decimal>,
    },
    CreateProduct {
        line_no: u32,
        name: String,
        price: Option<Decimal>,
        stock: Option<Decimal>,
    },
    DeleteProduct {
        line_no: u32,
        product: String,
    },
}

impl OpInput {
    fn line_no(&self) -> u32 {
        match self {
            OpInput::Sale { line_no, .. }
            | OpInput::Restock { line_no, .. }
            | OpInput::AdjustDown { line_no, .. }
            | OpInput::SetPrice { line_no, .. }
            | OpInput::CreateProduct { line_no, .. }
            | OpInput::DeleteProduct { line_no, .. } => *line_no,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchInput {
    pub client_uuid: Uuid,
    pub raw_text: String,
    pub ops: Vec<OpInput>,
}

/// What is wrong with one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineErrorKind {
    /// The product reference is blank.
    NameBlank,
    /// A new product's name is not 1-60 characters.
    NameLength,
    /// `None`: not a number we can hold.
    Quantity(Option<Validation>),
    Price,
    Stock,
    NoteTooLong,
    // Found while planning or executing:
    NameTaken,
    ProductNotFound,
    StockInsufficient,
    LineTotalTooBig,
    TransactionTotalTooBig,
    LineNoTooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineError {
    pub line_no: u32,
    pub kind: LineErrorKind,
}

impl LineError {
    pub fn new(line_no: u32, kind: LineErrorKind) -> Self {
        Self { line_no, kind }
    }
}

/// Why a batch is refused before anything is looked up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchInvalid {
    /// Not 1-200 lines.
    OpCount,
    RawTextBlank,
    RawTextTooLong,
    DuplicateLineNo,
    /// Every bad line, ordered by `line_no`.
    Lines(Vec<LineError>),
}

/// A validated line. Product references are `name_key`s (lowercase, single
/// spaces) so the planner can match them against the user's products.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Sale {
        line_no: u32,
        key: String,
        quantity: Decimal,
    },
    Restock {
        line_no: u32,
        key: String,
        quantity: Decimal,
    },
    /// `note` is trimmed, at most 200 characters, `None` when blank.
    AdjustDown {
        line_no: u32,
        key: String,
        quantity: Decimal,
        note: Option<String>,
    },
    SetPrice {
        line_no: u32,
        key: String,
        price: i64,
    },
    /// `name` is normalized (trimmed, single spaces), 1-60 characters.
    CreateProduct {
        line_no: u32,
        name: String,
        price: i64,
        stock: i64,
    },
    DeleteProduct {
        line_no: u32,
        key: String,
    },
}

impl Op {
    pub fn line_no(&self) -> u32 {
        match self {
            Op::Sale { line_no, .. }
            | Op::Restock { line_no, .. }
            | Op::AdjustDown { line_no, .. }
            | Op::SetPrice { line_no, .. }
            | Op::CreateProduct { line_no, .. }
            | Op::DeleteProduct { line_no, .. } => *line_no,
        }
    }
}

/// A fully validated request. `ops` are sorted by `line_no`.
#[derive(Debug)]
pub struct Batch {
    pub client_uuid: Uuid,
    pub raw_text: String,
    pub ops: Vec<Op>,
}

impl Batch {
    /// Batch checks come first; line checks are all collected. `raw_text` is
    /// kept exactly as typed.
    pub fn new(input: BatchInput) -> Result<Batch, BatchInvalid> {
        if input.ops.is_empty() || input.ops.len() > MAX_OPS {
            return Err(BatchInvalid::OpCount);
        }
        if input.raw_text.trim().is_empty() {
            return Err(BatchInvalid::RawTextBlank);
        }
        if input.raw_text.chars().count() > MAX_RAW_TEXT_CHARS {
            return Err(BatchInvalid::RawTextTooLong);
        }
        let mut seen = HashSet::new();
        if !input.ops.iter().all(|op| seen.insert(op.line_no())) {
            return Err(BatchInvalid::DuplicateLineNo);
        }

        let (mut ops, mut errors) = validate_ops(&input.ops);
        if !errors.is_empty() {
            errors.sort_by_key(|e| e.line_no);
            return Err(BatchInvalid::Lines(errors));
        }
        ops.sort_by_key(Op::line_no);
        Ok(Batch {
            client_uuid: input.client_uuid,
            raw_text: input.raw_text,
            ops,
        })
    }
}

fn validate_ops(inputs: &[OpInput]) -> (Vec<Op>, Vec<LineError>) {
    let mut ops = Vec::with_capacity(inputs.len());
    let mut errors = Vec::new();
    for input in inputs {
        match validate_op(input) {
            Ok(op) => ops.push(op),
            Err(e) => errors.push(e),
        }
    }
    (ops, errors)
}

fn validate_op(input: &OpInput) -> Result<Op, LineError> {
    let line_no = input.line_no();
    let line = |kind| LineError::new(line_no, kind);
    match input {
        OpInput::Sale {
            product, quantity, ..
        } => Ok(Op::Sale {
            line_no,
            key: product_key(line_no, product)?,
            quantity: quantity_of(line_no, *quantity)?,
        }),
        OpInput::Restock {
            product, quantity, ..
        } => Ok(Op::Restock {
            line_no,
            key: product_key(line_no, product)?,
            quantity: quantity_of(line_no, *quantity)?,
        }),
        OpInput::AdjustDown {
            product,
            quantity,
            note,
            ..
        } => Ok(Op::AdjustDown {
            line_no,
            key: product_key(line_no, product)?,
            quantity: quantity_of(line_no, *quantity)?,
            note: clean_note(note.as_deref()).map_err(|_| line(LineErrorKind::NoteTooLong))?,
        }),
        OpInput::SetPrice { product, price, .. } => Ok(Op::SetPrice {
            line_no,
            key: product_key(line_no, product)?,
            price: price_of(line_no, *price)?,
        }),
        OpInput::DeleteProduct { product, .. } => Ok(Op::DeleteProduct {
            line_no,
            key: product_key(line_no, product)?,
        }),
        OpInput::CreateProduct {
            name, price, stock, ..
        } => {
            let name = normalize_product_name(name);
            if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
                return Err(line(LineErrorKind::NameLength));
            }
            Ok(Op::CreateProduct {
                line_no,
                name,
                price: price_of(line_no, *price)?,
                stock: whole(*stock)
                    .and_then(|d| d.to_i64())
                    .filter(|s| (0..=MAX_QUANTITY).contains(s))
                    .ok_or_else(|| line(LineErrorKind::Stock))?,
            })
        }
    }
}

fn product_key(line_no: u32, product: &str) -> Result<String, LineError> {
    let key = name_key(product);
    if key.is_empty() {
        return Err(LineError::new(line_no, LineErrorKind::NameBlank));
    }
    Ok(key)
}

/// A number that is whole (`2` and `2.0` both count).
fn whole(n: Option<Decimal>) -> Option<Decimal> {
    n.filter(|d| d.fract().is_zero())
}

fn price_of(line_no: u32, n: Option<Decimal>) -> Result<i64, LineError> {
    whole(n)
        .and_then(|d| d.to_i64())
        .filter(|p| *p >= 0)
        .ok_or(LineError::new(line_no, LineErrorKind::Price))
}

fn quantity_of(line_no: u32, n: Option<Decimal>) -> Result<Decimal, LineError> {
    let invalid = |v| LineError::new(line_no, LineErrorKind::Quantity(v));
    let d = n.ok_or_else(|| invalid(None))?;
    whole_quantity("Jumlah", d).map_err(|v| invalid(Some(v)))?;
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shared::validation::ValidationKind;

    fn dec(n: i64) -> Option<Decimal> {
        Some(Decimal::from(n))
    }

    fn sale(line_no: u32, product: &str, quantity: Option<Decimal>) -> OpInput {
        OpInput::Sale {
            line_no,
            product: product.into(),
            quantity,
        }
    }

    fn batch(ops: Vec<OpInput>) -> BatchInput {
        BatchInput {
            client_uuid: Uuid::nil(),
            raw_text: "nasi goreng 2".into(),
            ops,
        }
    }

    #[test]
    fn validates_every_op_and_sorts_by_line() {
        let b = Batch::new(batch(vec![
            OpInput::DeleteProduct {
                line_no: 3,
                product: " Kopi  Susu ".into(),
            },
            sale(1, "Nasi Goreng", dec(2)),
            OpInput::CreateProduct {
                line_no: 2,
                name: "Es  Teh".into(),
                price: dec(5000),
                stock: dec(10),
            },
            OpInput::Restock {
                line_no: 4,
                product: "a".into(),
                quantity: Some(Decimal::new(20, 1)),
            },
            OpInput::AdjustDown {
                line_no: 5,
                product: "a".into(),
                quantity: dec(1),
                note: None,
            },
            OpInput::SetPrice {
                line_no: 6,
                product: "a".into(),
                price: dec(6000),
            },
            OpInput::AdjustDown {
                line_no: 7,
                product: "a".into(),
                quantity: dec(1),
                note: Some("  basi ".into()),
            },
        ]))
        .expect("valid");
        let nos: Vec<u32> = b.ops.iter().map(Op::line_no).collect();
        assert_eq!(nos, [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(
            b.ops[5],
            Op::SetPrice {
                line_no: 6,
                key: "a".into(),
                price: 6000
            }
        );
        assert!(matches!(&b.ops[6], Op::AdjustDown { note: Some(n), .. } if n == "basi"));
        assert_eq!(
            b.ops[0],
            Op::Sale {
                line_no: 1,
                key: "nasi goreng".into(),
                quantity: Decimal::from(2)
            }
        );
        assert_eq!(
            b.ops[1],
            Op::CreateProduct {
                line_no: 2,
                name: "Es Teh".into(),
                price: 5000,
                stock: 10
            }
        );
        assert_eq!(
            b.ops[2],
            Op::DeleteProduct {
                line_no: 3,
                key: "kopi susu".into()
            }
        );
    }

    #[test]
    fn batch_level_checks() {
        let ok = sale(1, "a", dec(1));
        let err = |b: BatchInput| Batch::new(b).unwrap_err();
        assert_eq!(err(batch(vec![])), BatchInvalid::OpCount);
        let many = (1..=201).map(|n| sale(n, "a", dec(1))).collect();
        assert_eq!(err(batch(many)), BatchInvalid::OpCount);
        let dup = OpInput::Restock {
            line_no: 1,
            product: "a".into(),
            quantity: dec(1),
        };
        assert_eq!(
            err(batch(vec![ok.clone(), dup])),
            BatchInvalid::DuplicateLineNo
        );
        let mut b = batch(vec![ok.clone()]);
        b.raw_text = "  \n".into();
        assert_eq!(err(b), BatchInvalid::RawTextBlank);
        let mut b = batch(vec![ok]);
        b.raw_text = "x".repeat(MAX_RAW_TEXT_CHARS + 1);
        assert_eq!(err(b), BatchInvalid::RawTextTooLong);
    }

    fn create(line_no: u32, name: &str, price: Option<Decimal>, stock: Option<Decimal>) -> OpInput {
        OpInput::CreateProduct {
            line_no,
            name: name.into(),
            price,
            stock,
        }
    }

    #[test]
    fn bad_values_are_line_errors_in_order() {
        let half = Some(Decimal::new(25, 1));
        let BatchInvalid::Lines(errors) = Batch::new(batch(vec![
            sale(5, "a", dec(1)),
            sale(1, "a", half),
            OpInput::Restock {
                line_no: 2,
                product: "a".into(),
                quantity: dec(0),
            },
            OpInput::AdjustDown {
                line_no: 3,
                product: "a".into(),
                quantity: dec(1_000_000_000),
                note: None,
            },
            create(4, "x", Some(Decimal::new(15, 1)), dec(1)),
            create(6, "x", dec(-1), dec(1)),
            create(7, "   ", dec(1), dec(1)),
            create(8, "x", dec(1), half),
            sale(9, "  ", dec(1)),
            sale(10, "a", None),
            OpInput::AdjustDown {
                line_no: 11,
                product: "a".into(),
                quantity: dec(1),
                note: Some("x".repeat(201)),
            },
        ]))
        .unwrap_err() else {
            panic!("expected line errors")
        };
        let not_whole = Some(Validation {
            field: "Jumlah",
            kind: ValidationKind::NotWhole,
        });
        let kinds: Vec<_> = errors.iter().map(|e| (e.line_no, e.kind.clone())).collect();
        assert_eq!(
            kinds,
            [
                (1, LineErrorKind::Quantity(not_whole)),
                (
                    2,
                    LineErrorKind::Quantity(Some(Validation {
                        field: "Jumlah",
                        kind: ValidationKind::NotPositive
                    }))
                ),
                (
                    3,
                    LineErrorKind::Quantity(Some(Validation {
                        field: "Jumlah",
                        kind: ValidationKind::TooBig { max: MAX_QUANTITY }
                    }))
                ),
                (4, LineErrorKind::Price),
                (6, LineErrorKind::Price),
                (7, LineErrorKind::NameLength),
                (8, LineErrorKind::Stock),
                (9, LineErrorKind::NameBlank),
                (10, LineErrorKind::Quantity(None)),
                (11, LineErrorKind::NoteTooLong),
            ]
        );
    }
}
