//! `/transactions` endpoints and their JSON shapes. Quantities are whole
//! numbers in v1, so they go out as plain integers; money is whole rupiah.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Number, json};
use uuid::Uuid;

use super::error::{AppError, ErrorCode};
use super::extract::{ApiJson, ApiPath, ApiQuery};
use super::products::rfc3339;
use super::state::AppState;
use crate::application::context::Ctx;
use crate::application::ports::paging::{Cursor, Page, clamp_limit};
use crate::application::usecases::transactions::{self as uc, TransactionError};
use crate::catat::dto::{LineError, lines_invalid};
use crate::domain::transactions::{
    DaySummary, HistoryEntry, LineProblem, ReviseLine, ReviseShape, Transaction, TransactionItem,
    TransactionListItem,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/transactions", get(list))
        .route("/transactions/{id}", get(detail))
        .route("/transactions/{id}/void", post(void_one))
        .route("/transactions/{id}/revise", post(revise_one))
}

impl From<TransactionError> for AppError {
    fn from(err: TransactionError) -> Self {
        match err {
            TransactionError::Invalid(v) => v.into(),
            TransactionError::InvalidDate => AppError::validation(
                ErrorCode::InvalidValue,
                "date",
                "Tanggal harus berformat YYYY-MM-DD.",
            ),
            TransactionError::InvalidCursor => {
                AppError::validation(ErrorCode::InvalidValue, "cursor", "Cursor tidak valid.")
            }
            TransactionError::InvalidBody(reason) => {
                AppError::new(ErrorCode::InvalidBody).with_details(json!({ "reason": reason }))
            }
            TransactionError::Forbidden => AppError::forbidden(),
            TransactionError::NotFound => AppError::not_found(),
            TransactionError::AlreadyVoided => AppError::new(ErrorCode::AlreadyVoided),
            TransactionError::ReviseShape(shape) => {
                let reason = match shape {
                    ReviseShape::ItemCount => "items harus berisi 1-200 item.",
                    ReviseShape::ItemRef => {
                        "Setiap item harus punya salah satu dari item_id atau product_id."
                    }
                };
                AppError::new(ErrorCode::InvalidBody)
                    .with_status(StatusCode::UNPROCESSABLE_ENTITY)
                    .with_details(json!({ "reason": reason }))
            }
            TransactionError::LinesInvalid(invalid) => {
                let lines: Vec<LineError> = invalid
                    .lines
                    .into_iter()
                    .map(|i| line_error(i.line_no, i.problem))
                    .collect();
                lines_invalid(&lines)
            }
            TransactionError::NoChanges => AppError::new(ErrorCode::NoChanges),
            TransactionError::Repo(e) => e.into(),
        }
    }
}

fn line_error(line_no: u32, problem: LineProblem) -> LineError {
    let (code, message) = match problem {
        LineProblem::ItemNotFound => (
            ErrorCode::ItemNotFound,
            "Item bukan bagian dari transaksi ini.".to_owned(),
        ),
        LineProblem::ProductNotFound => (
            ErrorCode::ProductNotFound,
            "Produk tidak ditemukan.".to_owned(),
        ),
        LineProblem::InvalidQuantity(None) => {
            (ErrorCode::InvalidQuantity, "Jumlah tidak valid.".to_owned())
        }
        LineProblem::InvalidQuantity(Some(v)) => (
            ErrorCode::InvalidQuantity,
            AppError::from(v).message().to_owned(),
        ),
        LineProblem::StockInsufficient => {
            (ErrorCode::StockInsufficient, "Stok tidak cukup.".to_owned())
        }
    };
    LineError::new(line_no, code, message)
}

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

#[derive(Deserialize)]
struct ListQuery {
    date: Option<String>,
    cursor: Option<String>,
    limit: Option<i64>,
}

#[derive(Serialize)]
struct ListResponse {
    #[serde(flatten)]
    page: Page<ListItemResponse>,
    /// Only on the first page (no `cursor`).
    day: Option<DayResponse>,
}

async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiQuery(q): ApiQuery<ListQuery>,
) -> Result<Json<ListResponse>, AppError> {
    let limit = clamp_limit(q.limit);
    let decode = |c: &str| {
        Cursor::decode(c)
            .map(|c| (c.occurred_at, c.id))
            .map_err(|_| TransactionError::InvalidCursor)
    };
    let list = uc::list(
        &state.db,
        &state.clock,
        &ctx,
        q.date.as_deref(),
        q.cursor.as_deref(),
        decode,
        limit,
    )
    .await?;
    let rows = list.rows.into_iter().map(ListItemResponse::from).collect();
    Ok(Json(ListResponse {
        page: Page::new(rows, limit, |t| t.cursor),
        day: list.day.map(Into::into),
    }))
}

async fn detail(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<TransactionResponse>, AppError> {
    Ok(Json(uc::detail(&state.db, &ctx, id).await?.into()))
}

#[derive(Deserialize)]
struct VoidRequest {
    reason: Option<String>,
}

async fn void_one(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i64>,
    body: Bytes,
) -> Result<Json<TransactionResponse>, AppError> {
    // An empty body means no reason; anything else must be valid JSON.
    let read = || {
        if body.is_empty() {
            return Ok(None);
        }
        serde_json::from_slice::<VoidRequest>(&body)
            .map(|r| r.reason)
            .map_err(|e| TransactionError::InvalidBody(e.to_string()))
    };
    Ok(Json(uc::void(&state.db, &ctx, id, read).await?.into()))
}

#[derive(Deserialize)]
struct ReviseRequest {
    client_uuid: Uuid,
    items: Vec<ReviseItem>,
}

/// `{item_id, quantity}` keeps an old item, `{product_id, quantity}` adds one.
/// The quantity is a JSON number so `2.5` is a line error, not a 400.
#[derive(Deserialize)]
struct ReviseItem {
    item_id: Option<i64>,
    product_id: Option<i64>,
    quantity: Number,
}

async fn revise_one(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i64>,
    ApiJson(req): ApiJson<ReviseRequest>,
) -> Result<(StatusCode, Json<TransactionResponse>), AppError> {
    let lines: Vec<ReviseLine> = req
        .items
        .into_iter()
        .map(|l| ReviseLine {
            item_id: l.item_id,
            product_id: l.product_id,
            // None when not representable (such as `1e30`).
            quantity: l.quantity.to_string().parse().ok(),
        })
        .collect();
    let (created, t) = uc::revise(&state.db, &ctx, id, req.client_uuid, &lines).await?;
    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(t.into())))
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
