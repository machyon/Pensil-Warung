//! Keyset paging on `(occurred_at DESC, id DESC)`. The cursor is opaque to
//! clients; encoding it is the HTTP adapter's job.

use time::OffsetDateTime;

pub const DEFAULT_LIMIT: i64 = 20;
pub const MAX_LIMIT: i64 = 100;

/// `limit` query value clamped to `1..=100`, default 20.
pub fn clamp_limit(limit: Option<i64>) -> i64 {
    limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT)
}

/// Position of the last row of a page. Microseconds, the precision of `timestamptz`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub occurred_at: OffsetDateTime,
    pub id: i64,
}

/// A page of rows and the encoded cursor of the next one, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

impl<T> Page<T> {
    /// `rows` were fetched with `LIMIT limit + 1`: an extra row means there is
    /// a next page, and the cursor (made by `key`) points at the last row that is kept.
    pub fn with_key(mut rows: Vec<T>, limit: i64, key: impl Fn(&T) -> String) -> Self {
        let limit = limit as usize;
        let next_cursor = (rows.len() > limit).then(|| {
            rows.truncate(limit);
            key(&rows[limit - 1])
        });
        Page {
            items: rows,
            next_cursor,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_is_clamped() {
        assert_eq!(clamp_limit(None), 20);
        assert_eq!(clamp_limit(Some(0)), 1);
        assert_eq!(clamp_limit(Some(-5)), 1);
        assert_eq!(clamp_limit(Some(500)), 100);
        assert_eq!(clamp_limit(Some(7)), 7);
    }

    #[test]
    fn cursor_only_when_more_rows() {
        let p = Page::with_key(vec![3, 2, 1], 2, |n| n.to_string());
        assert_eq!(p.items, [3, 2]);
        assert_eq!(p.next_cursor.as_deref(), Some("2"));
        assert!(
            Page::with_key(vec![3, 2], 2, |n| n.to_string())
                .next_cursor
                .is_none()
        );
    }
}
