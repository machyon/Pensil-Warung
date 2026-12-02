//! Laporan Analitik rules. Only completed transactions count and days are WIB.
//! Percentages are `f64` (one decimal), money and quantities are whole numbers.

use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy::MidpointAwayFromZero;
use rust_decimal::prelude::ToPrimitive;
use time::Date;

use super::shared::time::{Month, parse_day, parse_month, previous_month};

pub const TREND_MONTHS: usize = 12;
pub const TOP_ITEMS: i64 = 5;
pub const DAY_ITEMS: i64 = 3;
/// Days with sales a month needs before weekday averages mean anything.
pub const MIN_SALES_DAYS: i64 = 14;

/// Why a `month` or `date` parameter was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateProblem {
    Format,
    Future,
}

/// The `month` parameter: default the current WIB month (`today`'s); a bad
/// format or a month after the current one is refused.
pub fn resolve_month(param: Option<&str>, today: Date) -> Result<Month, DateProblem> {
    let current = today.replace_day(1).expect("day 1 exists");
    let month = match param {
        None => current,
        Some(s) => parse_month(s).ok_or(DateProblem::Format)?,
    };
    if month > current {
        return Err(DateProblem::Future);
    }
    Ok(month)
}

/// The `{date}` path value: `YYYY-MM-DD`, not after `today`.
pub fn resolve_day(s: &str, today: Date) -> Result<Date, DateProblem> {
    let day = parse_day(s).ok_or(DateProblem::Format)?;
    if day > today {
        return Err(DateProblem::Future);
    }
    Ok(day)
}

/// The 12 months ending with `month`, oldest first.
pub fn trend_months(month: Month) -> Vec<Month> {
    let mut months = vec![month];
    for _ in 1..TREND_MONTHS {
        months.insert(0, previous_month(months[0]));
    }
    months
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthRevenue {
    pub month: Month,
    pub revenue: i64,
}

/// `months` in order, each with its revenue from `rows` or 0.
pub fn fill_trend(months: Vec<Month>, rows: &[MonthRevenue]) -> Vec<MonthRevenue> {
    months
        .into_iter()
        .map(|month| MonthRevenue {
            month,
            revenue: rows
                .iter()
                .find(|r| r.month == month)
                .map_or(0, |r| r.revenue),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Previous {
    pub month: Month,
    pub revenue: i64,
    /// `None` when the previous revenue is 0.
    pub change_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeekdayAvg {
    /// 1 = Monday .. 7 = Sunday.
    pub weekday: i16,
    pub avg_revenue: i64,
}

/// A weekday average and how many of its days had sales.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeekdayRow {
    pub avg: WeekdayAvg,
    pub sales_days: i64,
}

/// The averages, or `None` below `MIN_SALES_DAYS` days with sales.
pub fn weekday_avg(rows: Vec<WeekdayRow>) -> Option<Vec<WeekdayAvg>> {
    let sales_days: i64 = rows.iter().map(|r| r.sales_days).sum();
    (sales_days >= MIN_SALES_DAYS).then(|| rows.into_iter().map(|r| r.avg).collect())
}

/// One group of sold lines. `product_id` and `stock` are `None` once the product was deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoldItem {
    pub product_id: Option<i64>,
    pub name: String,
    pub qty: i64,
    pub revenue: i64,
    pub stock: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonthSummary {
    pub month: Month,
    pub through_day: u8,
    pub revenue: i64,
    pub transaction_count: i64,
    pub previous: Previous,
    pub trend: Vec<MonthRevenue>,
    pub weekday_avg: Option<Vec<WeekdayAvg>>,
    pub top_items: Vec<SoldItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaySales {
    pub day: Date,
    pub transaction_count: i64,
    pub revenue: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayItems {
    /// Top 3 by quantity, then revenue.
    pub items: Vec<SoldItem>,
    /// `total` minus the revenue of `items`.
    pub other_revenue: i64,
    pub total: i64,
}

impl DayItems {
    pub fn new(items: Vec<SoldItem>, total: i64) -> Self {
        let other_revenue = total - items.iter().map(|i| i.revenue).sum::<i64>();
        DayItems {
            items,
            other_revenue,
            total,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonthItem {
    pub item: SoldItem,
    /// Share of the month's `total_qty`, one decimal.
    pub share_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsold {
    pub id: i64,
    pub name: String,
    pub stock: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonthItems {
    /// Whole-month figures, whatever the name filter is.
    pub total_qty: i64,
    pub revenue: i64,
    pub items: Vec<MonthItem>,
    pub unsold: Vec<Unsold>,
}

impl MonthItems {
    /// `all` is every item sold in the month, `shown` the ones that pass the name filter.
    pub fn new(all: &[SoldItem], shown: Vec<SoldItem>, unsold: Vec<Unsold>) -> Self {
        let total_qty: i64 = all.iter().map(|r| r.qty).sum();
        let revenue: i64 = all.iter().map(|r| r.revenue).sum();
        let items = shown
            .into_iter()
            .map(|item| MonthItem {
                share_pct: share_pct(item.qty, total_qty),
                item,
            })
            .collect();
        MonthItems {
            total_qty,
            revenue,
            items,
            unsold,
        }
    }
}

pub fn whole(d: Decimal) -> i64 {
    d.to_i64().unwrap_or_default()
}

/// `(current - previous) / previous` as a percentage to one decimal, in
/// `Decimal` so no float rounding; `None` when `previous` is 0.
pub fn change_pct(current: i64, previous: i64) -> Option<f64> {
    if previous == 0 {
        return None;
    }
    (Decimal::from(current - previous) * Decimal::from(100) / Decimal::from(previous))
        .round_dp_with_strategy(1, MidpointAwayFromZero)
        .to_f64()
}

/// `part / whole` as a percentage to one decimal, in `Decimal` like `change_pct`.
pub fn share_pct(part: i64, whole: i64) -> f64 {
    if whole == 0 {
        return 0.0;
    }
    (Decimal::from(part) * Decimal::from(100) / Decimal::from(whole))
        .round_dp_with_strategy(1, MidpointAwayFromZero)
        .to_f64()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;
    use crate::domain::shared::time::format_month;

    #[test]
    fn change_pct_rounds_to_one_decimal() {
        assert_eq!(change_pct(18_175_000, 16_800_000), Some(8.2));
        assert_eq!(change_pct(50, 100), Some(-50.0));
        assert_eq!(change_pct(1, 3), Some(-66.7));
        assert_eq!(change_pct(100, 0), None);
        assert_eq!(change_pct(0, 0), None);
    }

    #[test]
    fn share_pct_rounds_to_one_decimal() {
        assert_eq!(share_pct(1, 3), 33.3);
        assert_eq!(share_pct(2, 3), 66.7);
        assert_eq!(share_pct(5, 5), 100.0);
        assert_eq!(share_pct(0, 0), 0.0);
    }

    #[test]
    fn month_rejects_bad_and_future() {
        let today = date!(2026 - 11 - 17);
        assert_eq!(resolve_month(None, today), Ok(date!(2026 - 11 - 01)));
        assert_eq!(resolve_month(Some("nope"), today), Err(DateProblem::Format));
        assert_eq!(
            resolve_month(Some("2026-12"), today),
            Err(DateProblem::Future)
        );
        assert_eq!(
            resolve_month(Some("2020-01"), today),
            Ok(date!(2020 - 01 - 01))
        );
    }

    #[test]
    fn day_rejects_bad_and_future() {
        let today = date!(2026 - 11 - 17);
        assert_eq!(resolve_day("2026-11-17", today), Ok(today));
        assert_eq!(resolve_day("17-11-2026", today), Err(DateProblem::Format));
        assert_eq!(resolve_day("2026-11-18", today), Err(DateProblem::Future));
    }

    #[test]
    fn trend_fills_missing_months_with_zero() {
        let months = trend_months(date!(2026 - 02 - 01));
        assert_eq!(months.len(), TREND_MONTHS);
        assert_eq!(format_month(months[0]), "2025-03");
        let rows = [MonthRevenue {
            month: date!(2026 - 02 - 01),
            revenue: 7,
        }];
        let trend = fill_trend(months, &rows);
        assert_eq!(trend[11].revenue, 7);
        assert_eq!(trend[0].revenue, 0);
    }

    #[test]
    fn weekday_avg_needs_enough_sales_days() {
        let row = |sales_days| WeekdayRow {
            avg: WeekdayAvg {
                weekday: 1,
                avg_revenue: 10,
            },
            sales_days,
        };
        assert_eq!(weekday_avg(vec![row(MIN_SALES_DAYS - 1)]), None);
        assert_eq!(weekday_avg(vec![row(7), row(7)]).map(|v| v.len()), Some(2));
    }

    #[test]
    fn day_items_other_revenue_is_the_rest() {
        let item = |revenue| SoldItem {
            product_id: None,
            name: "x".into(),
            qty: 1,
            revenue,
            stock: None,
        };
        assert_eq!(
            DayItems::new(vec![item(30), item(20)], 80).other_revenue,
            30
        );
    }
}
