//! Analytics SQL and row mapping, read-only. Every query is scoped by `user_id`
//! and counts completed transactions only.

use rust_decimal::Decimal;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

use super::PgSession;
use super::products::like_pattern;
use crate::application::ports::analytics::AnalyticsRepo;
use crate::application::ports::db::RepoError;
use crate::domain::analytics::{
    DaySales, MonthRevenue, SoldItem, Unsold, WeekdayAvg, WeekdayRow, whole,
};
use crate::domain::shared::time::Month;

impl AnalyticsRepo for PgSession {
    async fn months(&mut self, user: Uuid) -> Result<Vec<MonthRevenue>, RepoError> {
        let rows = self
            .client()
            .query(
                "SELECT date_trunc('month', day)::date AS month, sum(revenue)::bigint AS revenue
                   FROM v_daily_sales WHERE user_id = $1
                  GROUP BY 1 ORDER BY 1 DESC",
                &[&user],
            )
            .await?;
        Ok(rows
            .iter()
            .map(|r| MonthRevenue {
                month: r.get("month"),
                revenue: r.get("revenue"),
            })
            .collect())
    }

    async fn period(
        &mut self,
        user: Uuid,
        month: Month,
        days: u8,
    ) -> Result<(i64, i64), RepoError> {
        let end = month + Duration::days(days.into());
        let row = self
            .client()
            .query_one(
                "SELECT COALESCE(sum(revenue), 0)::bigint AS revenue,
                        COALESCE(sum(transaction_count), 0)::bigint AS n
                   FROM v_daily_sales WHERE user_id = $1 AND day >= $2 AND day < $3",
                &[&user, &month, &end],
            )
            .await?;
        Ok((row.get("revenue"), row.get("n")))
    }

    async fn revenue_by_month(
        &mut self,
        user: Uuid,
        from: Month,
        to: Month,
    ) -> Result<Vec<MonthRevenue>, RepoError> {
        let rows = self
            .client()
            .query(
                "SELECT date_trunc('month', day)::date AS month, sum(revenue)::bigint AS revenue
                   FROM v_daily_sales
                  WHERE user_id = $1 AND day >= $2 AND day < $3
                  GROUP BY 1",
                &[&user, &from, &to],
            )
            .await?;
        Ok(rows
            .iter()
            .map(|r| MonthRevenue {
                month: r.get("month"),
                revenue: r.get("revenue"),
            })
            .collect())
    }

    /// Grouped by product when it still exists (current name and stock), else by
    /// the name snapshot on the item.
    async fn sold_items(
        &mut self,
        user: Uuid,
        (start, end): (OffsetDateTime, OffsetDateTime),
        limit: Option<i64>,
        q: Option<&str>,
    ) -> Result<Vec<SoldItem>, RepoError> {
        let pattern = like_pattern(q);
        let rows = self
            .client()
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
                &[&user, &start, &end, &limit, &pattern],
            )
            .await?;
        Ok(rows
            .iter()
            .map(|r| SoldItem {
                product_id: r.get("product_id"),
                name: r.get("name"),
                qty: whole(r.get("qty")),
                revenue: r.get("revenue"),
                stock: r.get::<_, Option<Decimal>>("stock").map(whole),
            })
            .collect())
    }

    async fn days(
        &mut self,
        user: Uuid,
        month: Month,
        through: u8,
        before: Option<Date>,
        limit: i64,
    ) -> Result<Vec<DaySales>, RepoError> {
        let end = month + Duration::days(through.into());
        let rows = self
            .client()
            .query(
                "SELECT day, transaction_count, revenue::bigint AS revenue
                   FROM v_daily_sales
                  WHERE user_id = $1 AND day >= $2 AND day < $3
                    AND ($4::date IS NULL OR day < $4)
                  ORDER BY day DESC LIMIT $5",
                &[&user, &month, &end, &before, &limit],
            )
            .await?;
        Ok(rows
            .iter()
            .map(|r| DaySales {
                day: r.get("day"),
                transaction_count: r.get("transaction_count"),
                revenue: r.get("revenue"),
            })
            .collect())
    }

    async fn day_total(&mut self, user: Uuid, day: Date) -> Result<i64, RepoError> {
        Ok(self
            .client()
            .query_one(
                "SELECT COALESCE(sum(revenue), 0)::bigint FROM v_daily_sales
                  WHERE user_id = $1 AND day = $2",
                &[&user, &day],
            )
            .await?
            .get(0))
    }

    async fn unsold(
        &mut self,
        user: Uuid,
        (start, end): (OffsetDateTime, OffsetDateTime),
        q: Option<&str>,
    ) -> Result<Vec<Unsold>, RepoError> {
        let pattern = like_pattern(q);
        Ok(self
            .client()
            .query(
                "SELECT id, name, stock FROM products p
                  WHERE user_id = $1 AND ($4::text IS NULL OR name ILIKE $4)
                    AND NOT EXISTS (
                        SELECT 1 FROM transaction_items i
                          JOIN transactions t ON t.id = i.transaction_id
                         WHERE i.product_id = p.id AND t.status = 'completed'
                           AND t.occurred_at >= $2 AND t.occurred_at < $3)
                  ORDER BY lower(name), id",
                &[&user, &start, &end, &pattern],
            )
            .await?
            .iter()
            .map(|r| Unsold {
                id: r.get("id"),
                name: r.get("name"),
                stock: whole(r.get("stock")),
            })
            .collect())
    }

    async fn weekday_rows(
        &mut self,
        user: Uuid,
        month: Month,
        days: u8,
    ) -> Result<Vec<WeekdayRow>, RepoError> {
        let last = month + Duration::days(i64::from(days) - 1);
        let rows = self
            .client()
            .query(
                "SELECT extract(isodow FROM d)::smallint AS weekday,
                        round(COALESCE(sum(s.revenue), 0)::numeric / count(*))::bigint AS avg_revenue,
                        count(s.day) AS sales_days
                   FROM generate_series($2::date, $3::date, interval '1 day') AS d
                   LEFT JOIN v_daily_sales s ON s.user_id = $1 AND s.day = d::date
                  GROUP BY 1 ORDER BY 1",
                &[&user, &month, &last],
            )
            .await?;
        Ok(rows
            .iter()
            .map(|r| WeekdayRow {
                avg: WeekdayAvg {
                    weekday: r.get("weekday"),
                    avg_revenue: r.get("avg_revenue"),
                },
                sales_days: r.get("sales_days"),
            })
            .collect())
    }
}
