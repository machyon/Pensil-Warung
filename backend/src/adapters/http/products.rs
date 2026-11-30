//! `/products` endpoints. Every route needs `product.manage` and only sees
//! the caller's own products.

use std::time::Duration;

use axum::extract::{DefaultBodyLimit, Multipart, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::error::{AppError, ErrorCode};
use super::extract::{ApiJson, ApiPath, ApiQuery};
use super::response::{Created, NoContent};
use super::state::AppState;
use crate::application::context::Ctx;
use crate::application::ports::paging::{Cursor, Page, clamp_limit};
use crate::application::usecases::products::{self as uc, Media, ProductError, ProductView};
use crate::domain::products::{Movement, NewProductInput, ProductInvalid, ProductPatchInput};

/// Largest `photo` field accepted by `PUT /products/{id}/photo`.
const PHOTO_MAX_BYTES: usize = 5 * 1024 * 1024;
/// Room for the multipart framing around the photo, so a photo just under the
/// limit is not cut off by the body limit.
const MULTIPART_ALLOWANCE: usize = 64 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/products", get(list_products).post(create_one))
        .route("/products/bulk", post(create_bulk))
        .route(
            "/products/{id}",
            get(get_one).patch(patch_one).delete(delete_one),
        )
        .route("/products/{id}/movements", get(movements))
        .route(
            "/products/{id}/photo",
            put(put_photo)
                .delete(delete_photo)
                .layer(DefaultBodyLimit::max(PHOTO_MAX_BYTES + MULTIPART_ALLOWANCE)),
        )
}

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

impl From<ProductError> for AppError {
    fn from(err: ProductError) -> Self {
        match err {
            ProductError::Invalid(e) => e.into(),
            ProductError::Forbidden => AppError::forbidden(),
            ProductError::InvalidCursor => {
                AppError::validation(ErrorCode::InvalidValue, "cursor", "Cursor tidak valid.")
            }
            ProductError::NotFound => AppError::not_found(),
            ProductError::DuplicateName(index) => name_taken(index),
            ProductError::StorageUnavailable => AppError::new(ErrorCode::StorageUnavailable),
            ProductError::PayloadTooLarge => AppError::new(ErrorCode::PayloadTooLarge),
            ProductError::BadUpload(reason) => {
                AppError::new(ErrorCode::InvalidBody).with_details(json!({ "reason": reason }))
            }
            ProductError::UnsupportedImage => AppError::new(ErrorCode::UnsupportedImage),
            ProductError::Internal => AppError::internal(),
            ProductError::Repo(e) => e.into(),
        }
    }
}

pub fn rfc3339(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

/// Stock is a whole number in v1, so it goes out as a plain integer.
#[derive(Serialize)]
struct ProductResponse {
    id: i64,
    name: String,
    price: i64,
    stock: i64,
    photo_url: Option<String>,
    created_at: String,
    updated_at: String,
}

impl From<ProductView> for ProductResponse {
    fn from(v: ProductView) -> Self {
        let p = v.product;
        ProductResponse {
            id: p.id,
            name: p.name,
            price: p.price,
            stock: p.stock.to_i64().unwrap_or_default(),
            photo_url: v.photo_url,
            created_at: rfc3339(p.created_at),
            updated_at: rfc3339(p.updated_at),
        }
    }
}

/// Quantities are whole numbers in v1, so they go out as plain integers.
#[derive(Serialize)]
struct MovementResponse {
    id: i64,
    reason: String,
    delta: i64,
    stock_after: i64,
    note: Option<String>,
    created_at: String,
    transaction_id: Option<i64>,
}

impl From<Movement> for MovementResponse {
    fn from(m: Movement) -> Self {
        MovementResponse {
            id: m.id,
            reason: m.reason,
            delta: m.delta.to_i64().unwrap_or_default(),
            stock_after: m.stock_after.to_i64().unwrap_or_default(),
            note: m.note,
            created_at: rfc3339(m.created_at),
            transaction_id: m.transaction_id,
        }
    }
}

/// Photo storage for the use cases. Storage is set but its config is not only
/// in tests: the TTL falls back to the config default.
fn media(state: &AppState) -> Media<'_> {
    let url_ttl = state
        .config
        .storage
        .as_ref()
        .map_or(Duration::from_secs(3600), |c| c.image_url_ttl);
    Media {
        storage: state.storage.as_deref(),
        url_ttl,
    }
}

#[derive(Deserialize)]
struct ListQuery {
    q: Option<String>,
}

#[derive(Serialize)]
struct ListResponse {
    items: Vec<ProductResponse>,
    count: usize,
}

async fn list_products(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiQuery(query): ApiQuery<ListQuery>,
) -> Result<Json<ListResponse>, AppError> {
    let views = uc::list(&state.db, &media(&state), &ctx, query.q.as_deref()).await?;
    let items: Vec<ProductResponse> = views.into_iter().map(Into::into).collect();
    Ok(Json(ListResponse {
        count: items.len(),
        items,
    }))
}

async fn get_one(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<ProductResponse>, AppError> {
    Ok(Json(
        uc::get(&state.db, &media(&state), &ctx, id).await?.into(),
    ))
}

#[derive(Deserialize)]
struct MovementsQuery {
    cursor: Option<String>,
    limit: Option<i64>,
}

async fn movements(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i64>,
    ApiQuery(q): ApiQuery<MovementsQuery>,
) -> Result<Json<Page<MovementResponse>>, AppError> {
    let limit = clamp_limit(q.limit);
    let decode = |c: &str| {
        Cursor::decode(c)
            .map(|c| (c.occurred_at, c.id))
            .map_err(|_| ProductError::InvalidCursor)
    };
    let rows = uc::movements(&state.db, &ctx, id, q.cursor.as_deref(), decode, limit).await?;
    let page = Page::new(rows, limit, |m| Cursor {
        occurred_at: m.created_at,
        id: m.id,
    });
    Ok(Json(Page {
        items: page.items.into_iter().map(MovementResponse::from).collect(),
        next_cursor: page.next_cursor,
    }))
}

/// All fields optional. `stock` is the new absolute stock (an integer).
#[derive(Deserialize)]
struct PatchBody {
    name: Option<String>,
    price: Option<i64>,
    stock: Option<i64>,
    note: Option<String>,
}

async fn patch_one(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i64>,
    ApiJson(body): ApiJson<PatchBody>,
) -> Result<Json<ProductResponse>, AppError> {
    let input = ProductPatchInput {
        name: body.name,
        price: body.price,
        stock: body.stock,
        note: body.note,
    };
    let view = uc::update(&state.db, &media(&state), &ctx, id, input).await?;
    Ok(Json(view.into()))
}

/// Hard delete: movements go with it, sale items keep their snapshots.
async fn delete_one(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i64>,
) -> Result<NoContent, AppError> {
    uc::delete(&state.db, &media(&state), &ctx, id).await?;
    Ok(NoContent)
}

/// `stock` is an integer: a decimal such as 1.5 is rejected as `invalid_body`.
#[derive(Deserialize)]
struct NewProductBody {
    name: String,
    price: i64,
    stock: i64,
}

impl From<NewProductBody> for NewProductInput {
    fn from(b: NewProductBody) -> Self {
        NewProductInput {
            name: b.name,
            price: b.price,
            stock: b.stock,
        }
    }
}

async fn create_one(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiJson(body): ApiJson<NewProductBody>,
) -> Result<Created<ProductResponse>, AppError> {
    let view = uc::create(&state.db, &media(&state), &ctx, body.into()).await?;
    Ok(Created(view.into()))
}

#[derive(Deserialize)]
struct BulkBody {
    items: Vec<NewProductBody>,
}

#[derive(Serialize)]
struct BulkResponse {
    items: Vec<ProductResponse>,
}

/// All or nothing. A duplicate is 409 `name_taken` with `details.index`: the
/// later item for a clash inside the batch, or the item that hit an existing product.
async fn create_bulk(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiJson(body): ApiJson<BulkBody>,
) -> Result<Created<BulkResponse>, AppError> {
    let inputs = body.items.into_iter().map(Into::into).collect();
    let views = uc::create_bulk(&state.db, &media(&state), &ctx, inputs).await?;
    Ok(Created(BulkResponse {
        items: views.into_iter().map(Into::into).collect(),
    }))
}

/// Reads the `photo` field of the multipart body. A body over the route's
/// limit surfaces here as 413.
async fn read_photo_field(mut multipart: Multipart) -> Result<Vec<u8>, ProductError> {
    let to_error = |e: axum::extract::multipart::MultipartError| {
        if e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
            ProductError::PayloadTooLarge
        } else {
            ProductError::BadUpload("multipart tidak valid")
        }
    };
    while let Some(field) = multipart.next_field().await.map_err(to_error)? {
        if field.name() == Some("photo") {
            let bytes = field.bytes().await.map_err(to_error)?;
            if bytes.len() > PHOTO_MAX_BYTES {
                return Err(ProductError::PayloadTooLarge);
            }
            return Ok(bytes.to_vec());
        }
    }
    Err(ProductError::BadUpload("field photo wajib diisi"))
}

/// Replaces the product's photo (see `usecases::products::put_photo`).
async fn put_photo(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i64>,
    multipart: Multipart,
) -> Result<Json<ProductResponse>, AppError> {
    let read = move || read_photo_field(multipart);
    let view = uc::put_photo(&state.db, &media(&state), &state.photos, &ctx, id, read).await?;
    Ok(Json(view.into()))
}

/// Removes the product's photo. Idempotent: 204 even when there was none.
async fn delete_photo(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i64>,
) -> Result<NoContent, AppError> {
    uc::delete_photo(&state.db, &media(&state), &ctx, id).await?;
    Ok(NoContent)
}
