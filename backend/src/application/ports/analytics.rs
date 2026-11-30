//! Analytics storage port: rows only, always scoped to `user`. Only completed
//! transactions count.

use std::future::Future;

use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::db::RepoError;
use crate::domain::analytics::{DaySales, MonthRevenue, SoldItem, Unsold, WeekdayRow};
use crate::domain::shared::time::Month;

pub trait AnalyticsRepo: Send {
    /// Months with completed sales, newest first.
    fn months(
        &mut self,
        user: Uuid,
    ) -> impl Future<Output = Result<Vec<MonthRevenue>, RepoError>> + Send;

    /// Revenue and transaction count of days 1..=`days` of `month`.
    fn period(
        &mut self,
        user: Uuid,
        month: Month,
        days: u8,
    ) -> impl Future<Output = Result<(i64, i64), RepoError>> + Send;

    /// Revenue per month for months in `[from, to)`; months without sales are absent.
    fn revenue_by_month(
        &mut self,
        user: Uuid,
        from: Month,
        to: Month,
    ) -> impl Future<Output = Result<Vec<MonthRevenue>, RepoError>> + Send;

    /// Sold items in `[start, end)` by quantity, then revenue, at most `limit`
    /// (`None` = all), only those whose name contains `q` (blank = all).
    fn sold_items(
        &mut self,
        user: Uuid,
        bounds: (OffsetDateTime, OffsetDateTime),
        limit: Option<i64>,
        q: Option<&str>,
    ) -> impl Future<Output = Result<Vec<SoldItem>, RepoError>> + Send;

    /// Days of `month` up to `through` that have sales, newest first, strictly
    /// before `before` when given.
    fn days(
        &mut self,
        user: Uuid,
        month: Month,
        through: u8,
        before: Option<Date>,
        limit: i64,
    ) -> impl Future<Output = Result<Vec<DaySales>, RepoError>> + Send;

    /// Revenue of one WIB day.
    fn day_total(
        &mut self,
        user: Uuid,
        day: Date,
    ) -> impl Future<Output = Result<i64, RepoError>> + Send;

    /// Products matching `q` (blank = all) with no sale in `[start, end)`.
    fn unsold(
        &mut self,
        user: Uuid,
        bounds: (OffsetDateTime, OffsetDateTime),
        q: Option<&str>,
    ) -> impl Future<Output = Result<Vec<Unsold>, RepoError>> + Send;

    /// Average revenue per weekday over every calendar day 1..=`days` of `month`,
    /// days without sales counting as 0.
    fn weekday_rows(
        &mut self,
        user: Uuid,
        month: Month,
        days: u8,
    ) -> impl Future<Output = Result<Vec<WeekdayRow>, RepoError>> + Send;
}
