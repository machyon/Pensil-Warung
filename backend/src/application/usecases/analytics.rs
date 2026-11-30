//! Analytics use cases. Each checks the permission first, then parses the
//! `month`/`date` parameters (today comes from the `Clock`).

use thiserror::Error;
use time::Date;

use crate::application::context::{Ctx, Forbidden};
use crate::application::ports::analytics::AnalyticsRepo;
use crate::application::ports::clock::Clock;
use crate::application::ports::db::{Database, RepoError};
use crate::domain::analytics::{
    DAY_ITEMS, DateProblem, DayItems, DaySales, MonthItems, MonthRevenue, MonthSummary, Previous,
    TOP_ITEMS, change_pct, fill_trend, resolve_day, resolve_month, trend_months, weekday_avg,
};
use crate::domain::auth::Perm;
use crate::domain::shared::time::{
    month_bounds, month_days_bounds, next_month, same_days_previous_month, through_day, wib_date,
    wib_day_bounds,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AnalyticsError {
    /// The `month` parameter is malformed or in the future.
    #[error("invalid month")]
    Month(DateProblem),
    /// The `{date}` value is malformed or in the future.
    #[error("invalid date")]
    Day(DateProblem),
    /// The cursor could not be decoded (by the caller-supplied decoder).
    #[error("invalid cursor")]
    InvalidCursor,
    #[error("forbidden")]
    Forbidden,
    #[error(transparent)]
    Repo(#[from] RepoError),
}

impl From<Forbidden> for AnalyticsError {
    fn from(_: Forbidden) -> Self {
        AnalyticsError::Forbidden
    }
}

/// Months with completed sales, newest first.
pub async fn months<D>(db: &D, ctx: &Ctx) -> Result<Vec<MonthRevenue>, AnalyticsError>
where
    D: Database,
    D::Session: AnalyticsRepo,
{
    ctx.require(Perm::AnalyticsRead)?;
    Ok(db.session().await?.months(ctx.actor.id).await?)
}

/// Days 1..=`through_day` of the month (default: the current one) against the
/// same days of the previous month, the 12-month trend and the best sellers.
pub async fn summary<D>(
    db: &D,
    clock: &impl Clock,
    ctx: &Ctx,
    month: Option<&str>,
) -> Result<MonthSummary, AnalyticsError>
where
    D: Database,
    D::Session: AnalyticsRepo,
{
    ctx.require(Perm::AnalyticsRead)?;
    let today = wib_date(clock.now());
    let month = resolve_month(month, today).map_err(AnalyticsError::Month)?;
    let user = ctx.actor.id;
    let mut s = db.session().await?;
    let through = through_day(month, today);
    let (revenue, transaction_count) = s.period(user, month, through).await?;
    let (prev_month, prev_days) = same_days_previous_month(month, through);
    let (prev_revenue, _) = s.period(user, prev_month, prev_days).await?;
    let months = trend_months(month);
    let rows = s
        .revenue_by_month(user, months[0], next_month(month))
        .await?;
    let weekday_rows = s.weekday_rows(user, month, through).await?;
    let top_items = s
        .sold_items(
            user,
            month_days_bounds(month, through),
            Some(TOP_ITEMS),
            None,
        )
        .await?;
    Ok(MonthSummary {
        month,
        through_day: through,
        revenue,
        transaction_count,
        previous: Previous {
            month: prev_month,
            revenue: prev_revenue,
            change_pct: change_pct(revenue, prev_revenue),
        },
        trend: fill_trend(months, &rows),
        weekday_avg: weekday_avg(weekday_rows),
        top_items,
    })
}

/// Days of the month with sales, newest first, strictly before the cursor day.
/// Returns `limit + 1` rows; `decode` turns the raw cursor into a day.
pub async fn days<D>(
    db: &D,
    clock: &impl Clock,
    ctx: &Ctx,
    month: Option<&str>,
    cursor: Option<&str>,
    decode: impl FnOnce(&str) -> Result<Date, AnalyticsError>,
    limit: i64,
) -> Result<Vec<DaySales>, AnalyticsError>
where
    D: Database,
    D::Session: AnalyticsRepo,
{
    ctx.require(Perm::AnalyticsRead)?;
    let today = wib_date(clock.now());
    let month = resolve_month(month, today).map_err(AnalyticsError::Month)?;
    let before = cursor.map(decode).transpose()?;
    let mut s = db.session().await?;
    let through = through_day(month, today);
    Ok(s.days(ctx.actor.id, month, through, before, limit + 1)
        .await?)
}

/// One WIB day: its top 3 items, the rest as `other_revenue`, and the total.
pub async fn day_items<D>(
    db: &D,
    clock: &impl Clock,
    ctx: &Ctx,
    date: &str,
) -> Result<DayItems, AnalyticsError>
where
    D: Database,
    D::Session: AnalyticsRepo,
{
    ctx.require(Perm::AnalyticsRead)?;
    let day = resolve_day(date, wib_date(clock.now())).map_err(AnalyticsError::Day)?;
    let user = ctx.actor.id;
    let mut s = db.session().await?;
    let total = s.day_total(user, day).await?;
    let items = s
        .sold_items(user, wib_day_bounds(day), Some(DAY_ITEMS), None)
        .await?;
    Ok(DayItems::new(items, total))
}

/// Screen 09. Totals and shares are for the whole month; `q` only narrows the
/// `items` and `unsold` lists by name.
pub async fn month_items<D>(
    db: &D,
    clock: &impl Clock,
    ctx: &Ctx,
    month: Option<&str>,
    q: Option<&str>,
) -> Result<MonthItems, AnalyticsError>
where
    D: Database,
    D::Session: AnalyticsRepo,
{
    ctx.require(Perm::AnalyticsRead)?;
    let month = resolve_month(month, wib_date(clock.now())).map_err(AnalyticsError::Month)?;
    let user = ctx.actor.id;
    let bounds = month_bounds(month);
    let mut s = db.session().await?;
    let all = s.sold_items(user, bounds, None, None).await?;
    let shown = match q {
        Some(_) => s.sold_items(user, bounds, None, q).await?,
        None => all.clone(),
    };
    let unsold = s.unsold(user, bounds, q).await?;
    Ok(MonthItems::new(&all, shown, unsold))
}
