//! `/broadcasts` endpoints: the user feed and the broadcaster screens.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::error::{AppError, ErrorCode};
use super::extract::{ApiJson, ApiPath, ApiQuery};
use super::response::Created;
use super::state::AppState;
use crate::application::context::Ctx;
use crate::application::usecases::broadcasts::{self as uc, BroadcastError};
use crate::common::pagination::{Cursor, Page, clamp_limit};
use crate::domain::broadcasts::{
    Broadcast, BroadcastInvalid, BroadcastPatchInput, BroadcastWithBody, BroadcasterDetail,
    BroadcasterHome, NewBroadcastInput,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/broadcasts", get(list))
        .route("/broadcasts/{id}", get(detail))
        .route(
            "/broadcaster/broadcasts",
            get(broadcaster_home).post(create_one),
        )
        .route(
            "/broadcaster/broadcasts/{id}",
            get(broadcaster_detail).patch(update_one),
        )
        .route("/broadcaster/broadcasts/{id}/cancel", post(cancel_one))
}

impl From<BroadcastError> for AppError {
    fn from(err: BroadcastError) -> Self {
        match err {
            BroadcastError::Invalid(e) => e.into(),
            BroadcastError::Forbidden => AppError::forbidden(),
            BroadcastError::NotFound => AppError::not_found(),
            BroadcastError::NotEditable => AppError::new(ErrorCode::NotEditable),
            BroadcastError::Repo(e) => e.into(),
        }
    }
}

impl From<BroadcastInvalid> for AppError {
    fn from(err: BroadcastInvalid) -> Self {
        match err {
            BroadcastInvalid::Category => AppError::validation(
                ErrorCode::InvalidValue,
                "category",
                "category harus update, berita, info atau tips.",
            ),
            BroadcastInvalid::Field(v) => v.into(),
            BroadcastInvalid::TimePassed => AppError::validation(
                ErrorCode::TimePassed,
                "send_at",
                "Waktu kirim harus di masa depan.",
            ),
            BroadcastInvalid::NothingToUpdate => AppError::new(ErrorCode::NothingToUpdate),
        }
    }
}

/// An RFC 3339 time. Whether it is in the future is a domain rule.
fn parse_send_at(send_at: &str) -> Result<OffsetDateTime, AppError> {
    OffsetDateTime::parse(send_at, &Rfc3339).map_err(|_| {
        AppError::validation(
            ErrorCode::InvalidValue,
            "send_at",
            "send_at harus berformat RFC 3339.",
        )
    })
}

#[derive(Serialize)]
struct ItemResponse {
    id: i32,
    category: String,
    title: String,
    summary: String,
    has_body: bool,
    #[serde(with = "time::serde::rfc3339")]
    shown_at: OffsetDateTime,
}

impl From<Broadcast> for ItemResponse {
    fn from(b: Broadcast) -> Self {
        ItemResponse {
            id: b.id,
            category: b.category,
            title: b.title,
            summary: b.summary,
            has_body: b.has_body,
            shown_at: b.shown_at,
        }
    }
}

#[derive(Serialize)]
struct WithBodyResponse {
    #[serde(flatten)]
    item: ItemResponse,
    body: Option<String>,
}

impl From<BroadcastWithBody> for WithBodyResponse {
    fn from(b: BroadcastWithBody) -> Self {
        WithBodyResponse {
            item: b.broadcast.into(),
            body: b.body,
        }
    }
}

#[derive(Serialize)]
struct DetailResponse {
    #[serde(flatten)]
    broadcast: WithBodyResponse,
    effective_status: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    created_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    cancelled_at: Option<OffsetDateTime>,
    cancelled_by_name: Option<String>,
}

impl From<BroadcasterDetail> for DetailResponse {
    fn from(d: BroadcasterDetail) -> Self {
        DetailResponse {
            broadcast: d.broadcast.into(),
            effective_status: d.effective_status,
            created_at: d.created_at,
            created_by_name: d.created_by_name,
            cancelled_at: d.cancelled_at,
            cancelled_by_name: d.cancelled_by_name,
        }
    }
}

#[derive(Serialize)]
struct HomeResponse {
    recipient_count: i64,
    scheduled: Vec<ItemResponse>,
    sent: Page<ItemResponse>,
}

impl HomeResponse {
    fn new(home: BroadcasterHome, limit: i64) -> Self {
        let sent = home.sent.into_iter().map(ItemResponse::from).collect();
        HomeResponse {
            recipient_count: home.recipient_count,
            scheduled: home.scheduled.into_iter().map(Into::into).collect(),
            sent: Page::new(sent, limit, |b| Cursor {
                occurred_at: b.shown_at,
                id: b.id.into(),
            }),
        }
    }
}

async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
) -> Result<Json<Vec<ItemResponse>>, AppError> {
    let items = uc::feed(&state.db, &ctx).await?;
    Ok(Json(items.into_iter().map(Into::into).collect()))
}

async fn detail(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i32>,
) -> Result<Json<WithBodyResponse>, AppError> {
    Ok(Json(uc::feed_one(&state.db, &ctx, id).await?.into()))
}

#[derive(Deserialize)]
struct HomeQuery {
    cursor: Option<String>,
    limit: Option<i64>,
}

async fn broadcaster_home(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiQuery(q): ApiQuery<HomeQuery>,
) -> Result<Json<HomeResponse>, AppError> {
    let before = q.cursor.as_deref().map(Cursor::decode).transpose()?;
    let limit = clamp_limit(q.limit);
    let home = uc::home(
        &state.db,
        &ctx,
        before.map(|c| (c.occurred_at, c.id)),
        limit,
    )
    .await?;
    Ok(Json(HomeResponse::new(home, limit)))
}

#[derive(Deserialize)]
struct NewBroadcastBody {
    category: String,
    title: String,
    summary: String,
    body: Option<String>,
    /// RFC 3339 time to schedule, or `null` (or missing) to send now.
    send_at: Option<String>,
}

async fn create_one(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiJson(b): ApiJson<NewBroadcastBody>,
) -> Result<Created<DetailResponse>, AppError> {
    let input = NewBroadcastInput {
        category: b.category,
        title: b.title,
        summary: b.summary,
        body: b.body,
        send_at: b.send_at.as_deref().map(parse_send_at).transpose()?,
    };
    let made = uc::create(&state.db, &state.clock, &ctx, input).await?;
    Ok(Created(made.into()))
}

async fn broadcaster_detail(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i32>,
) -> Result<Json<DetailResponse>, AppError> {
    Ok(Json(uc::detail(&state.db, &ctx, id).await?.into()))
}

#[derive(Deserialize)]
struct PatchBody {
    category: Option<String>,
    title: Option<String>,
    summary: Option<String>,
    body: Option<String>,
    /// Missing keeps the schedule, `null` sends now, a time reschedules.
    #[serde(default, with = "serde_with::rust::double_option")]
    send_at: Option<Option<String>>,
}

async fn update_one(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i32>,
    ApiJson(b): ApiJson<PatchBody>,
) -> Result<Json<DetailResponse>, AppError> {
    let input = BroadcastPatchInput {
        category: b.category,
        title: b.title,
        summary: b.summary,
        body: b.body,
        send_at: b
            .send_at
            .map(|s| s.as_deref().map(parse_send_at).transpose())
            .transpose()?,
    };
    let updated = uc::update(&state.db, &state.clock, &ctx, id, input).await?;
    Ok(Json(updated.into()))
}

async fn cancel_one(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(id): ApiPath<i32>,
) -> Result<Json<DetailResponse>, AppError> {
    Ok(Json(uc::cancel(&state.db, &ctx, id).await?.into()))
}
