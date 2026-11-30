//! Shim: the pure date math moved to `domain::shared::time`. What is left needs
//! the system clock or builds `AppError`s, and goes with analytics.

use time::macros::format_description;
use time::{Date, OffsetDateTime};

pub use crate::domain::shared::time::*;
use crate::error::{AppError, AppResult, ErrorCode};

pub fn today_wib() -> Date {
    wib_date(OffsetDateTime::now_utc())
}

fn bad_month(message: &'static str) -> AppError {
    AppError::validation(ErrorCode::InvalidValue, "month", message)
}

pub fn current_month_wib() -> Month {
    today_wib().replace_day(1).expect("day 1 exists")
}

/// The `month` query parameter: default the current WIB month; a bad format or
/// a month after the current one is 422 `invalid_value` on `month`.
pub fn resolve_month(param: Option<&str>) -> AppResult<Month> {
    let current = current_month_wib();
    let month = match param {
        None => current,
        Some(s) => parse_month(s).ok_or_else(|| bad_month("Bulan harus berformat YYYY-MM."))?,
    };
    if month > current {
        return Err(bad_month("Bulan tidak boleh di masa depan."));
    }
    Ok(month)
}

/// The `{date}` path value: `YYYY-MM-DD`, not after today (WIB); otherwise
/// 422 `invalid_value` on `date`.
pub fn resolve_day(s: &str) -> AppResult<Date> {
    let bad = |m: &'static str| AppError::validation(ErrorCode::InvalidValue, "date", m);
    let day = Date::parse(s, format_description!("[year]-[month]-[day]"))
        .map_err(|_| bad("Tanggal harus berformat YYYY-MM-DD."))?;
    if day > today_wib() {
        return Err(bad("Tanggal tidak boleh di masa depan."));
    }
    Ok(day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_is_a_wib_date() {
        let (start, end) = wib_day_bounds(today_wib());
        let now = OffsetDateTime::now_utc();
        assert!(start <= now && now < end);
    }

    #[test]
    fn resolve_month_rejects_bad_and_future() {
        assert_eq!(resolve_month(None).unwrap(), current_month_wib());
        let next = format_month(next_month(current_month_wib()));
        for bad in ["nope", next.as_str()] {
            let e = resolve_month(Some(bad)).unwrap_err();
            assert_eq!(e.code(), ErrorCode::InvalidValue, "{bad}");
        }
        assert!(resolve_month(Some("2020-01")).is_ok());
    }
}
