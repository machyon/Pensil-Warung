//! `POST /catat`: one Simpan as one atomic batch.
//!
//! Numbers arrive as JSON numbers (not Rust integers or decimals) so that
//! `2.5` is a per-line error instead of a 400 for the whole body: each one
//! becomes an `Option<Decimal>` (`None` when not representable, such as `1e30`)
//! and the domain judges it.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Number;
use uuid::Uuid;

use super::error::{AppError, ErrorCode, LineError, lines_invalid};
use super::extract::ApiJson;
use super::state::AppState;
use super::transactions::TransactionResponse;
use crate::application::context::Ctx;
use crate::application::usecases::catat::{self as uc, CatatError, ProductStock, Saved};
use crate::domain::catat::ops::{self, BatchInput, BatchInvalid, LineErrorKind, OpInput};
use crate::domain::shared::validation::MAX_QUANTITY;

pub fn routes() -> Router<AppState> {
    Router::new().route("/catat", post(catat))
}

#[derive(Debug, Deserialize)]
pub struct CatatRequest {
    pub client_uuid: Uuid,
    pub raw_text: String,
    pub ops: Vec<OpDto>,
}

/// One line as sent by the client. Unknown fields are ignored.
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum OpDto {
    Sale {
        line_no: u32,
        product: String,
        quantity: Number,
    },
    Restock {
        line_no: u32,
        product: String,
        quantity: Number,
    },
    AdjustDown {
        line_no: u32,
        product: String,
        quantity: Number,
        note: Option<String>,
    },
    SetPrice {
        line_no: u32,
        product: String,
        price: Number,
    },
    CreateProduct {
        line_no: u32,
        name: String,
        price: Number,
        stock: Number,
    },
    DeleteProduct {
        line_no: u32,
        product: String,
    },
}

/// `None` when the number is not representable (such as `1e30`).
fn decimal(n: Number) -> Option<Decimal> {
    n.to_string().parse().ok()
}

impl From<OpDto> for OpInput {
    fn from(dto: OpDto) -> Self {
        match dto {
            OpDto::Sale {
                line_no,
                product,
                quantity,
            } => OpInput::Sale {
                line_no,
                product,
                quantity: decimal(quantity),
            },
            OpDto::Restock {
                line_no,
                product,
                quantity,
            } => OpInput::Restock {
                line_no,
                product,
                quantity: decimal(quantity),
            },
            OpDto::AdjustDown {
                line_no,
                product,
                quantity,
                note,
            } => OpInput::AdjustDown {
                line_no,
                product,
                quantity: decimal(quantity),
                note,
            },
            OpDto::SetPrice {
                line_no,
                product,
                price,
            } => OpInput::SetPrice {
                line_no,
                product,
                price: decimal(price),
            },
            OpDto::CreateProduct {
                line_no,
                name,
                price,
                stock,
            } => OpInput::CreateProduct {
                line_no,
                name,
                price: decimal(price),
                stock: decimal(stock),
            },
            OpDto::DeleteProduct { line_no, product } => {
                OpInput::DeleteProduct { line_no, product }
            }
        }
    }
}

impl From<CatatRequest> for BatchInput {
    fn from(req: CatatRequest) -> Self {
        BatchInput {
            client_uuid: req.client_uuid,
            raw_text: req.raw_text,
            ops: req.ops.into_iter().map(Into::into).collect(),
        }
    }
}

/// A product touched by a batch, with its stock now.
#[derive(Debug, Serialize)]
pub struct ProductStockResponse {
    pub id: i64,
    pub name: String,
    pub price: i64,
    pub stock: i64,
}

impl From<ProductStock> for ProductStockResponse {
    fn from(p: ProductStock) -> Self {
        ProductStockResponse {
            id: p.id,
            name: p.name,
            price: p.price,
            stock: p.stock,
        }
    }
}

/// The `POST /catat` response body.
#[derive(Serialize)]
pub struct CatatResponse {
    pub transaction: Option<TransactionResponse>,
    pub products_changed: Vec<ProductStockResponse>,
    pub products_deleted: Vec<i64>,
}

impl From<Saved> for CatatResponse {
    fn from(s: Saved) -> Self {
        CatatResponse {
            transaction: s.transaction.map(Into::into),
            products_changed: s.products_changed.into_iter().map(Into::into).collect(),
            products_deleted: s.products_deleted,
        }
    }
}

/// The wire code and Indonesian message of one line problem.
fn line_error(e: ops::LineError) -> LineError {
    let (code, message) = match e.kind {
        LineErrorKind::NameBlank => (
            ErrorCode::InvalidName,
            "Nama produk wajib diisi.".to_owned(),
        ),
        LineErrorKind::NameLength => (
            ErrorCode::InvalidName,
            "Nama produk 1-60 karakter.".to_owned(),
        ),
        LineErrorKind::Quantity(None) => {
            (ErrorCode::InvalidQuantity, "Jumlah tidak valid.".to_owned())
        }
        LineErrorKind::Quantity(Some(v)) => (
            ErrorCode::InvalidQuantity,
            AppError::from(v).message().to_owned(),
        ),
        LineErrorKind::Price => (
            ErrorCode::InvalidPrice,
            "Harga harus berupa bilangan bulat, tidak boleh negatif.".to_owned(),
        ),
        LineErrorKind::Stock => (
            ErrorCode::InvalidValue,
            format!("Stok harus bilangan bulat 0-{MAX_QUANTITY}."),
        ),
        LineErrorKind::NoteTooLong => (
            ErrorCode::InvalidValue,
            "Alasan maksimal 200 karakter.".to_owned(),
        ),
        LineErrorKind::NameTaken => (
            ErrorCode::NameTaken,
            "Nama produk sudah digunakan.".to_owned(),
        ),
        LineErrorKind::ProductNotFound => (
            ErrorCode::ProductNotFound,
            "Produk tidak ditemukan.".to_owned(),
        ),
        LineErrorKind::StockInsufficient => {
            (ErrorCode::StockInsufficient, "Stok tidak cukup.".to_owned())
        }
        LineErrorKind::LineTotalTooBig => (
            ErrorCode::InvalidValue,
            "Total baris terlalu besar.".to_owned(),
        ),
        LineErrorKind::TransactionTotalTooBig => (
            ErrorCode::InvalidValue,
            "Total transaksi terlalu besar.".to_owned(),
        ),
        LineErrorKind::LineNoTooLarge => {
            (ErrorCode::InvalidValue, "line_no terlalu besar.".to_owned())
        }
    };
    LineError::new(e.line_no, code, message)
}

impl From<BatchInvalid> for AppError {
    fn from(err: BatchInvalid) -> Self {
        let invalid =
            |field, message| AppError::validation(ErrorCode::InvalidValue, field, message);
        match err {
            BatchInvalid::OpCount => invalid("ops", "ops harus berisi 1-200 baris."),
            BatchInvalid::RawTextBlank => invalid("raw_text", "raw_text wajib diisi."),
            BatchInvalid::RawTextTooLong => invalid("raw_text", "raw_text terlalu panjang."),
            BatchInvalid::DuplicateLineNo => invalid("ops", "line_no harus unik."),
            BatchInvalid::Lines(lines) => {
                let lines: Vec<LineError> = lines.into_iter().map(line_error).collect();
                lines_invalid(&lines)
            }
        }
    }
}

impl From<CatatError> for AppError {
    fn from(err: CatatError) -> Self {
        match err {
            CatatError::Forbidden => AppError::forbidden(),
            CatatError::Invalid(b) => b.into(),
            CatatError::Product(p) => p.into(),
            CatatError::NotFound => AppError::not_found(),
            CatatError::Repo(e) => e.into(),
        }
    }
}

async fn catat(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiJson(req): ApiJson<CatatRequest>,
) -> Result<(StatusCode, Json<CatatResponse>), AppError> {
    let (created, saved) = uc::save(&state.db, state.storage.as_deref(), &ctx, req.into()).await?;
    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(saved.into())))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::domain::catat::ops::{Batch, Op};

    fn request(ops: Value) -> CatatRequest {
        serde_json::from_value(json!({
            "client_uuid": "0193a1b2-0000-7000-8000-000000000000",
            "raw_text": "nasi goreng 2",
            "ops": ops,
        }))
        .expect("request")
    }

    fn validate(ops: Value) -> Result<Batch, BatchInvalid> {
        Batch::new(request(ops).into())
    }

    fn lines(err: BatchInvalid) -> Vec<LineError> {
        match err {
            BatchInvalid::Lines(l) => l.into_iter().map(line_error).collect(),
            other => panic!("expected line errors, got {other:?}"),
        }
    }

    #[test]
    fn parses_every_op_and_ignores_unknown_fields() {
        let batch = validate(json!([
            {"line_no": 3, "op": "delete_product", "product": " Kopi  Susu "},
            {"line_no": 1, "op": "sale", "product": "Nasi Goreng", "quantity": 2, "price": 1, "occurred_at": "x"},
            {"line_no": 2, "op": "create_product", "name": "Es  Teh", "price": 5000, "stock": 10},
            {"line_no": 4, "op": "restock", "product": "a", "quantity": 2.0},
            {"line_no": 5, "op": "adjust_down", "product": "a", "quantity": 1},
            {"line_no": 6, "op": "set_price", "product": "a", "price": 6000},
            {"line_no": 7, "op": "adjust_down", "product": "a", "quantity": 1, "note": "  basi "},
        ]))
        .expect("valid");
        let nos: Vec<u32> = batch.ops.iter().map(Op::line_no).collect();
        assert_eq!(nos, [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(
            batch.ops[0],
            Op::Sale {
                line_no: 1,
                key: "nasi goreng".into(),
                quantity: Decimal::from(2)
            }
        );
        assert_eq!(
            batch.ops[5],
            Op::SetPrice {
                line_no: 6,
                key: "a".into(),
                price: 6000
            }
        );
    }

    #[test]
    fn unknown_op_is_a_body_error() {
        let r: Result<CatatRequest, _> = serde_json::from_value(json!({
            "client_uuid": "0193a1b2-0000-7000-8000-000000000000",
            "raw_text": "x",
            "ops": [{"line_no": 1, "op": "explode"}],
        }));
        assert!(r.is_err());
    }

    #[test]
    fn bad_values_become_line_errors_not_400() {
        let errors = lines(
            validate(json!([
                {"line_no": 1, "op": "sale", "product": "a", "quantity": 2.5},
                {"line_no": 2, "op": "restock", "product": "a", "quantity": 0},
                {"line_no": 3, "op": "adjust_down", "product": "a", "quantity": 1000000000},
                {"line_no": 4, "op": "create_product", "name": "x", "price": 1.5, "stock": 1},
                {"line_no": 5, "op": "create_product", "name": "x", "price": -1, "stock": 1},
                {"line_no": 6, "op": "create_product", "name": "   ", "price": 1, "stock": 1},
                {"line_no": 7, "op": "create_product", "name": "x", "price": 1, "stock": 1.5},
                {"line_no": 8, "op": "sale", "product": "  ", "quantity": 1},
                {"line_no": 9, "op": "sale", "product": "a", "quantity": 1e30},
                {"line_no": 10, "op": "sale", "product": "a", "quantity": 1},
            ]))
            .unwrap_err(),
        );
        let got: Vec<_> = errors.iter().map(|e| (e.line_no, e.code)).collect();
        assert_eq!(
            got,
            [
                (1, ErrorCode::InvalidQuantity),
                (2, ErrorCode::InvalidQuantity),
                (3, ErrorCode::InvalidQuantity),
                (4, ErrorCode::InvalidPrice),
                (5, ErrorCode::InvalidPrice),
                (6, ErrorCode::InvalidName),
                (7, ErrorCode::InvalidValue),
                (8, ErrorCode::InvalidName),
                (9, ErrorCode::InvalidQuantity),
            ]
        );
        assert_eq!(errors[0].message, "Jumlah harus berupa bilangan bulat.");
        assert_eq!(errors[1].message, "Jumlah harus lebih dari 0.");
        assert_eq!(errors[6].message, "Stok harus bilangan bulat 0-999999999.");
        assert_eq!(errors[8].message, "Jumlah tidak valid.");
    }

    #[test]
    fn line_errors_render_as_lines_invalid_sorted() {
        let err: AppError = validate(json!([
            {"line_no": 5, "op": "sale", "product": "a", "quantity": 0},
            {"line_no": 2, "op": "sale", "product": "a", "quantity": 1.5},
        ]))
        .unwrap_err()
        .into();
        assert_eq!(err.code(), ErrorCode::LinesInvalid);
        assert_eq!(err.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[test]
    fn batch_checks_render_with_their_field() {
        let err: AppError = validate(json!([])).unwrap_err().into();
        assert_eq!(err.code(), ErrorCode::InvalidValue);
        assert_eq!(err.message(), "ops harus berisi 1-200 baris.");
        let dup = json!({"line_no": 1, "op": "sale", "product": "a", "quantity": 1});
        let err: AppError = validate(json!([dup.clone(), dup])).unwrap_err().into();
        assert_eq!(err.message(), "line_no harus unik.");
    }
}
