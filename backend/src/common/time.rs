//! Shim kept for `tests/transactions.rs`, which still calls `today_wib`;
//! branch 25 repoints that test and removes this file.

use time::{Date, OffsetDateTime};

use crate::domain::shared::time::wib_date;

pub fn today_wib() -> Date {
    wib_date(OffsetDateTime::now_utc())
}
