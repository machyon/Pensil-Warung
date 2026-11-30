//! Laporan Analitik. Only completed transactions count and days are WIB.

pub mod dto;
pub mod handlers;

use std::collections::HashMap;

use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy::MidpointAwayFromZero;
use rust_decimal::prelude::ToPrimitive;
use time::{Date, Duration, OffsetDateTime};
use tokio_postgres::GenericClient;
use uuid::Uuid;

use crate::adapters::pg::products::like_pattern;
use crate::common::time::{
    Month, format_month, month_bounds, month_days_bounds, next_month, previous_month,
    same_days_previous_month, through_day, today_wib, wib_day_bounds,
};
use crate::error::AppResult;
use dto::{
    DayItem, DayItems, DaySales, MonthItem, MonthItems, MonthRevenue, MonthSummary, Previous,
    TopItem, Unsold, WeekdayAvg,
};

const TREND_MONTHS: usize = 12;
const TOP_ITEMS: i64 = 5;
/// Days with sales a month needs before weekday averages mean anything.
const MIN_SALES_DAYS: i64 = 14;

/// Months with completed sales, newest first.
pub async fn months(client: &impl GenericClient, user_id: Uuid) -> AppResult<Vec<MonthRevenue>> {
    let rows = client
        .query(
            "SELECT date_trunc('month', day)::date AS month, sum(revenue)::bigint AS revenue
               FROM v_daily_sales WHERE user_id = $1
              GROUP BY 1 ORDER BY 1 DESC",
            &[&user_id],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| MonthRevenue {
            month: format_month(r.get::<_, Date>("month")),
            revenue: r.get("revenue"),
        })
        .collect())
}

/// Revenue and transaction count of days 1..=`days` of `month`.
async fn period(
    client: &impl GenericClient,
    user_id: Uuid,
    month: Month,
    days: u8,
) -> AppResult<(i64, i64)> {
    let end = month + Duration::days(days.into());
    let row = client
        .query_one(
            "SELECT COALESCE(sum(revenue), 0)::bigint AS revenue,
                    COALESCE(sum(transaction_count), 0)::bigint AS n
               FROM v_daily_sales WHERE user_id = $1 AND day >= $2 AND day < $3",
            &[&user_id, &month, &end],
        )
        .await?;
    Ok((row.get("revenue"), row.get("n")))
}

/// `(current - previous) / previous` as a percentage to one decimal, in
/// `Decimal` so no float rounding; `None` when `previous` is 0.
fn change_pct(current: i64, previous: i64) -> Option<f64> {
    if previous == 0 {
        return None;
    }
    (Decimal::from(current - previous) * Decimal::from(100) / Decimal::from(previous))
        .round_dp_with_strategy(1, MidpointAwayFromZero)
        .to_f64()
}

/// The 12 months ending with `month`, oldest first, zeros filled in.
async fn trend(
    client: &impl GenericClient,
    user_id: Uuid,
    month: Month,
) -> AppResult<Vec<MonthRevenue>> {
    let mut months = vec![month];
    for _ in 1..TREND_MONTHS {
        months.insert(0, previous_month(months[0]));
    }
    let rows = client
        .query(
            "SELECT date_trunc('month', day)::date AS month, sum(revenue)::bigint AS revenue
               FROM v_daily_sales
              WHERE user_id = $1 AND day >= $2 AND day < $3
              GROUP BY 1",
            &[&user_id, &months[0], &next_month(month)],
        )
        .await?;
    let by_month: HashMap<Date, i64> = rows
        .iter()
        .map(|r| (r.get("month"), r.get("revenue")))
        .collect();
    Ok(months
        .into_iter()
        .map(|m| MonthRevenue {
            month: format_month(m),
            revenue: by_month.get(&m).copied().unwrap_or(0),
        })
        .collect())
}

/// One group of sold lines.
struct Sold {
    product_id: Option<i64>,
    name: String,
    qty: i64,
    revenue: i64,
    stock: Option<i64>,
}

fn whole(d: Decimal) -> i64 {
    d.to_i64().unwrap_or_default()
}

/// Sold items in `[start, end)` by quantity, then revenue, at most `limit`
/// (`None` = all), only those whose name matches the ILIKE `pattern`.
/// Grouped by product when it still exists (current name and stock), else by
/// the name snapshot on the item.
async fn sold_items(
    client: &impl GenericClient,
    user_id: Uuid,
    (start, end): (OffsetDateTime, OffsetDateTime),
    limit: Option<i64>,
    pattern: Option<&str>,
) -> AppResult<Vec<Sold>> {
    let rows = client
        .query(
            "SELECT i.product_id, COALESCE(p.name, max(i.product_name)) AS name,
                    sum(i.quantity) AS qty, sum(i.line_total)::bigint AS revenue, p.stock
               FROM transaction_items i
               JOIN transactions t ON t.id = i.transaction_id
               LEFT JOIN products p ON p.id = i.product_id
              WHERE t.user_id = $1 AND t.status = 'completed'
                AND t.occurred_at >= $2 AND t.occurred_at < $3
                AND ($5::text IS NULL OR COALESCE(p.name, i.product_name) ILIKE $5)
              GROUP BY i.product_id,
                       CASE WHEN i.product_id IS NULL THEN i.product_name END,
                       p.name, p.stock
              ORDER BY qty DESC, revenue DESC, name
              LIMIT $4",
            &[&user_id, &start, &end, &limit, &pattern],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| Sold {
            product_id: r.get("product_id"),
            name: r.get("name"),
            qty: whole(r.get("qty")),
            revenue: r.get("revenue"),
            stock: r.get::<_, Option<Decimal>>("stock").map(whole),
        })
        .collect())
}

/// Best sellers of days 1..=`days` of `month`.
async fn top_items(
    client: &impl GenericClient,
    user_id: Uuid,
    month: Month,
    days: u8,
) -> AppResult<Vec<TopItem>> {
    let bounds = month_days_bounds(month, days);
    let rows = sold_items(client, user_id, bounds, Some(TOP_ITEMS), None).await?;
    Ok(rows
        .into_iter()
        .map(|r| TopItem {
            product_id: r.product_id,
            name: r.name,
            qty: r.qty,
            revenue: r.revenue,
            stock: r.stock,
        })
        .collect())
}

/// Days of `month` up to `through_day` that have sales, newest first, strictly
/// before `before` when given. Asks for `limit` rows (the caller passes limit + 1).
pub async fn days(
    client: &impl GenericClient,
    user_id: Uuid,
    month: Month,
    before: Option<Date>,
    limit: i64,
) -> AppResult<Vec<DaySales>> {
    let end = month + Duration::days(through_day(month, today_wib()).into());
    let rows = client
        .query(
            "SELECT day, transaction_count, revenue::bigint AS revenue
               FROM v_daily_sales
              WHERE user_id = $1 AND day >= $2 AND day < $3
                AND ($4::date IS NULL OR day < $4)
              ORDER BY day DESC LIMIT $5",
            &[&user_id, &month, &end, &before, &limit],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| DaySales {
            day: r.get::<_, Date>("day").to_string(),
            transaction_count: r.get("transaction_count"),
            revenue: r.get("revenue"),
        })
        .collect())
}

/// One WIB day: its top 3 items, the rest as `other_revenue`, and the total.
pub async fn day_items(
    client: &impl GenericClient,
    user_id: Uuid,
    day: Date,
) -> AppResult<DayItems> {
    let total: i64 = client
        .query_one(
            "SELECT COALESCE(sum(revenue), 0)::bigint FROM v_daily_sales
              WHERE user_id = $1 AND day = $2",
            &[&user_id, &day],
        )
        .await?
        .get(0);
    let items: Vec<DayItem> = sold_items(client, user_id, wib_day_bounds(day), Some(3), None)
        .await?
        .into_iter()
        .map(|r| DayItem {
            product_id: r.product_id,
            name: r.name,
            qty: r.qty,
            revenue: r.revenue,
        })
        .collect();
    let other_revenue = total - items.iter().map(|i| i.revenue).sum::<i64>();
    Ok(DayItems {
        items,
        other_revenue,
        total,
    })
}

/// `part / whole` as a percentage to one decimal, in `Decimal` like `change_pct`.
fn share_pct(part: i64, whole: i64) -> f64 {
    if whole == 0 {
        return 0.0;
    }
    (Decimal::from(part) * Decimal::from(100) / Decimal::from(whole))
        .round_dp_with_strategy(1, MidpointAwayFromZero)
        .to_f64()
        .unwrap_or_default()
}

/// Screen 09. `total_qty`, `revenue` and the shares are for the whole month;
/// `q` only narrows the `items` and `unsold` lists by name.
pub async fn month_items(
    client: &impl GenericClient,
    user_id: Uuid,
    month: Month,
    q: Option<&str>,
) -> AppResult<MonthItems> {
    let bounds = month_bounds(month);
    let pattern = like_pattern(q);
    let all = sold_items(client, user_id, bounds, None, None).await?;
    let total_qty: i64 = all.iter().map(|r| r.qty).sum();
    let revenue: i64 = all.iter().map(|r| r.revenue).sum();
    let shown = if pattern.is_some() {
        sold_items(client, user_id, bounds, None, pattern.as_deref()).await?
    } else {
        all
    };
    let items = shown
        .into_iter()
        .map(|r| MonthItem {
            product_id: r.product_id,
            name: r.name,
            qty: r.qty,
            share_pct: share_pct(r.qty, total_qty),
            revenue: r.revenue,
            stock: r.stock,
        })
        .collect();
    let unsold = client
        .query(
            "SELECT id, name, stock FROM products p
              WHERE user_id = $1 AND ($4::text IS NULL OR name ILIKE $4)
                AND NOT EXISTS (
                    SELECT 1 FROM transaction_items i
                      JOIN transactions t ON t.id = i.transaction_id
                     WHERE i.product_id = p.id AND t.status = 'completed'
                       AND t.occurred_at >= $2 AND t.occurred_at < $3)
              ORDER BY lower(name), id",
            &[&user_id, &bounds.0, &bounds.1, &pattern],
        )
        .await?
        .iter()
        .map(|r| Unsold {
            id: r.get("id"),
            name: r.get("name"),
            stock: whole(r.get("stock")),
        })
        .collect();
    Ok(MonthItems {
        total_qty,
        revenue,
        items,
        unsold,
    })
}

/// Average revenue per weekday over every calendar day 1..=`days` of `month`,
/// days without sales counting as 0. `None` below `MIN_SALES_DAYS` days with sales.
async fn weekday_avg(
    client: &impl GenericClient,
    user_id: Uuid,
    month: Month,
    days: u8,
) -> AppResult<Option<Vec<WeekdayAvg>>> {
    let last = month + Duration::days(i64::from(days) - 1);
    let rows = client
        .query(
            "SELECT extract(isodow FROM d)::smallint AS weekday,
                    round(COALESCE(sum(s.revenue), 0)::numeric / count(*))::bigint AS avg_revenue,
                    count(s.day) AS sales_days
               FROM generate_series($2::date, $3::date, interval '1 day') AS d
               LEFT JOIN v_daily_sales s ON s.user_id = $1 AND s.day = d::date
              GROUP BY 1 ORDER BY 1",
            &[&user_id, &month, &last],
        )
        .await?;
    let sales_days: i64 = rows.iter().map(|r| r.get::<_, i64>("sales_days")).sum();
    if sales_days < MIN_SALES_DAYS {
        return Ok(None);
    }
    Ok(Some(
        rows.iter()
            .map(|r| WeekdayAvg {
                weekday: r.get("weekday"),
                avg_revenue: r.get("avg_revenue"),
            })
            .collect(),
    ))
}

/// The month summary: days 1..=`through_day` against the same days of the
/// previous month, the 12-month trend and the best sellers.
pub async fn summary(
    client: &impl GenericClient,
    user_id: Uuid,
    month: Month,
) -> AppResult<MonthSummary> {
    let through = through_day(month, today_wib());
    let (revenue, transaction_count) = period(client, user_id, month, through).await?;
    let (prev_month, prev_days) = same_days_previous_month(month, through);
    let (prev_revenue, _) = period(client, user_id, prev_month, prev_days).await?;
    Ok(MonthSummary {
        month: format_month(month),
        through_day: through,
        revenue,
        transaction_count,
        previous: Previous {
            month: format_month(prev_month),
            revenue: prev_revenue,
            change_pct: change_pct(revenue, prev_revenue),
        },
        trend: trend(client, user_id, month).await?,
        weekday_avg: weekday_avg(client, user_id, month, through).await?,
        top_items: top_items(client, user_id, month, through).await?,
    })
}

#[cfg(test)]
mod tests {
    use super::{change_pct, share_pct};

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
}
