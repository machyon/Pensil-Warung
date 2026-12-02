//! `/analytics` endpoints and their JSON shapes. Money and quantities are whole numbers.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use super::error::{AppError, ErrorCode};
use super::extract::{ApiPath, ApiQuery};
use super::pagination::{decode_day, encode_day};
use super::state::AppState;
use crate::application::context::Ctx;
use crate::application::ports::paging::{Page, clamp_limit};
use crate::application::usecases::analytics::{self as uc, AnalyticsError};
use crate::domain::analytics::{self as d, DateProblem};
use crate::domain::shared::time::format_month;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/analytics/months", get(list_months))
        .route("/analytics/month", get(month_summary))
        .route("/analytics/month/days", get(month_days))
        .route("/analytics/month/items", get(month_items_list))
        .route("/analytics/days/{date}/items", get(day_items_list))
}

impl From<AnalyticsError> for AppError {
    fn from(err: AnalyticsError) -> Self {
        let bad = |field: &str, message: &'static str| {
            AppError::validation(ErrorCode::InvalidValue, field, message)
        };
        match err {
            AnalyticsError::Month(DateProblem::Format) => {
                bad("month", "Bulan harus berformat YYYY-MM.")
            }
            AnalyticsError::Month(DateProblem::Future) => {
                bad("month", "Bulan tidak boleh di masa depan.")
            }
            AnalyticsError::Day(DateProblem::Format) => {
                bad("date", "Tanggal harus berformat YYYY-MM-DD.")
            }
            AnalyticsError::Day(DateProblem::Future) => {
                bad("date", "Tanggal tidak boleh di masa depan.")
            }
            AnalyticsError::InvalidCursor => bad("cursor", "Cursor tidak valid."),
            AnalyticsError::Forbidden => AppError::forbidden(),
            AnalyticsError::Repo(e) => e.into(),
        }
    }
}

#[derive(Serialize)]
struct MonthRevenue {
    /// "YYYY-MM".
    month: String,
    revenue: i64,
}

impl From<d::MonthRevenue> for MonthRevenue {
    fn from(m: d::MonthRevenue) -> Self {
        MonthRevenue {
            month: format_month(m.month),
            revenue: m.revenue,
        }
    }
}

#[derive(Serialize)]
struct Previous {
    month: String,
    revenue: i64,
    /// One decimal; `null` when the previous revenue is 0.
    change_pct: Option<f64>,
}

#[derive(Serialize)]
struct WeekdayAvg {
    /// 1 = Monday .. 7 = Sunday.
    weekday: i16,
    avg_revenue: i64,
}

#[derive(Serialize)]
struct TopItem {
    /// `null` once the product was deleted.
    product_id: Option<i64>,
    name: String,
    qty: i64,
    revenue: i64,
    /// Current stock; `null` once the product was deleted.
    stock: Option<i64>,
}

impl From<d::SoldItem> for TopItem {
    fn from(i: d::SoldItem) -> Self {
        TopItem {
            product_id: i.product_id,
            name: i.name,
            qty: i.qty,
            revenue: i.revenue,
            stock: i.stock,
        }
    }
}

#[derive(Serialize)]
struct MonthSummary {
    month: String,
    through_day: u8,
    revenue: i64,
    transaction_count: i64,
    previous: Previous,
    /// 12 months, oldest first, ending with `month`.
    trend: Vec<MonthRevenue>,
    /// `null` while the month has fewer than 14 days with sales.
    weekday_avg: Option<Vec<WeekdayAvg>>,
    top_items: Vec<TopItem>,
}

impl From<d::MonthSummary> for MonthSummary {
    fn from(m: d::MonthSummary) -> Self {
        MonthSummary {
            month: format_month(m.month),
            through_day: m.through_day,
            revenue: m.revenue,
            transaction_count: m.transaction_count,
            previous: Previous {
                month: format_month(m.previous.month),
                revenue: m.previous.revenue,
                change_pct: m.previous.change_pct,
            },
            trend: m.trend.into_iter().map(Into::into).collect(),
            weekday_avg: m.weekday_avg.map(|v| {
                v.into_iter()
                    .map(|w| WeekdayAvg {
                        weekday: w.weekday,
                        avg_revenue: w.avg_revenue,
                    })
                    .collect()
            }),
            top_items: m.top_items.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Serialize)]
struct DaySales {
    /// "YYYY-MM-DD" (WIB).
    day: String,
    transaction_count: i64,
    revenue: i64,
}

#[derive(Serialize)]
struct DayItem {
    product_id: Option<i64>,
    name: String,
    qty: i64,
    revenue: i64,
}

#[derive(Serialize)]
struct DayItems {
    /// Top 3 by quantity, then revenue.
    items: Vec<DayItem>,
    /// `total` minus the revenue of `items`.
    other_revenue: i64,
    /// Revenue of the whole day.
    total: i64,
}

#[derive(Serialize)]
struct MonthItem {
    product_id: Option<i64>,
    name: String,
    qty: i64,
    /// Share of the month's `total_qty`, one decimal.
    share_pct: f64,
    revenue: i64,
    /// Current stock; `null` once the product was deleted.
    stock: Option<i64>,
}

#[derive(Serialize)]
struct Unsold {
    id: i64,
    name: String,
    stock: i64,
}

#[derive(Serialize)]
struct MonthItems {
    /// Whole-month figures, whatever `q` is.
    total_qty: i64,
    revenue: i64,
    items: Vec<MonthItem>,
    unsold: Vec<Unsold>,
}

#[derive(Deserialize)]
struct MonthQuery {
    month: Option<String>,
}

async fn month_summary(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiQuery(q): ApiQuery<MonthQuery>,
) -> Result<Json<MonthSummary>, AppError> {
    let summary = uc::summary(&state.db, &state.clock, &ctx, q.month.as_deref()).await?;
    Ok(Json(summary.into()))
}

async fn list_months(
    State(state): State<AppState>,
    ctx: Ctx,
) -> Result<Json<Vec<MonthRevenue>>, AppError> {
    let months = uc::months(&state.db, &ctx).await?;
    Ok(Json(months.into_iter().map(Into::into).collect()))
}

#[derive(Deserialize)]
struct DaysQuery {
    month: Option<String>,
    cursor: Option<String>,
    limit: Option<i64>,
}

async fn month_days(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiQuery(q): ApiQuery<DaysQuery>,
) -> Result<Json<Page<DaySales>>, AppError> {
    let limit = clamp_limit(q.limit);
    let decode = |c: &str| decode_day(c).map_err(|_| AnalyticsError::InvalidCursor);
    let rows = uc::days(
        &state.db,
        &state.clock,
        &ctx,
        q.month.as_deref(),
        q.cursor.as_deref(),
        decode,
        limit,
    )
    .await?;
    let rows = rows
        .into_iter()
        .map(|r| DaySales {
            day: r.day.to_string(),
            transaction_count: r.transaction_count,
            revenue: r.revenue,
        })
        .collect();
    Ok(Json(Page::with_key(rows, limit, |d| encode_day(&d.day))))
}

async fn day_items_list(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiPath(date): ApiPath<String>,
) -> Result<Json<DayItems>, AppError> {
    let r = uc::day_items(&state.db, &state.clock, &ctx, &date).await?;
    Ok(Json(DayItems {
        items: r
            .items
            .into_iter()
            .map(|i| DayItem {
                product_id: i.product_id,
                name: i.name,
                qty: i.qty,
                revenue: i.revenue,
            })
            .collect(),
        other_revenue: r.other_revenue,
        total: r.total,
    }))
}

#[derive(Deserialize)]
struct ItemsQuery {
    month: Option<String>,
    q: Option<String>,
}

async fn month_items_list(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiQuery(q): ApiQuery<ItemsQuery>,
) -> Result<Json<MonthItems>, AppError> {
    let r = uc::month_items(
        &state.db,
        &state.clock,
        &ctx,
        q.month.as_deref(),
        q.q.as_deref(),
    )
    .await?;
    Ok(Json(MonthItems {
        total_qty: r.total_qty,
        revenue: r.revenue,
        items: r
            .items
            .into_iter()
            .map(|m| MonthItem {
                product_id: m.item.product_id,
                name: m.item.name,
                qty: m.item.qty,
                share_pct: m.share_pct,
                revenue: m.item.revenue,
                stock: m.item.stock,
            })
            .collect(),
        unsold: r
            .unsold
            .into_iter()
            .map(|u| Unsold {
                id: u.id,
                name: u.name,
                stock: u.stock,
            })
            .collect(),
    }))
}
