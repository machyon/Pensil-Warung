//! Broadcasts: entities and the rules for creating and changing one. A scheduled
//! broadcast counts as sent once its time has come; `effective_status` says which.

use thiserror::Error;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::shared::validation::{Validation, max_len, trim_required};

const CATEGORIES: [&str; 4] = ["update", "berita", "info", "tips"];

/// A broadcast as listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Broadcast {
    pub id: i32,
    pub category: String,
    pub title: String,
    pub summary: String,
    pub has_body: bool,
    pub shown_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroadcastWithBody {
    pub broadcast: Broadcast,
    pub body: Option<String>,
}

/// What the broadcaster screens show, whatever the status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroadcasterDetail {
    pub broadcast: BroadcastWithBody,
    pub effective_status: String,
    pub created_at: OffsetDateTime,
    pub created_by_name: Option<String>,
    pub cancelled_at: Option<OffsetDateTime>,
    pub cancelled_by_name: Option<String>,
}

/// Broadcaster home. `sent` holds up to `limit + 1` rows, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroadcasterHome {
    pub recipient_count: i64,
    pub scheduled: Vec<Broadcast>,
    pub sent: Vec<Broadcast>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BroadcastInvalid {
    #[error("category is not one of update, berita, info, tips")]
    Category,
    #[error("invalid {}", .0.field)]
    Field(Validation),
    #[error("send_at is not RFC 3339")]
    SendAtFormat,
    #[error("send_at is not in the future")]
    TimePassed,
    #[error("patch has no fields")]
    NothingToUpdate,
}

impl From<Validation> for BroadcastInvalid {
    fn from(v: Validation) -> Self {
        BroadcastInvalid::Field(v)
    }
}

/// Unvalidated input to create a broadcast. `send_at` of `None` sends it now.
#[derive(Debug, Clone)]
pub struct NewBroadcastInput {
    pub category: String,
    pub title: String,
    pub summary: String,
    pub body: Option<String>,
    /// RFC 3339 text, parsed by the rules so permission is checked first.
    pub send_at: Option<String>,
}

/// A validated new broadcast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBroadcast {
    pub category: String,
    pub title: String,
    pub summary: String,
    pub body: Option<String>,
    pub send_at: Option<OffsetDateTime>,
}

impl NewBroadcast {
    pub fn new(input: NewBroadcastInput, now: OffsetDateTime) -> Result<Self, BroadcastInvalid> {
        check_category(&input.category)?;
        Ok(NewBroadcast {
            category: input.category,
            title: check_title(&input.title)?,
            summary: check_summary(&input.summary)?,
            body: input.body.as_deref().and_then(check_body),
            send_at: input
                .send_at
                .as_deref()
                .map(|t| check_send_at(t, now))
                .transpose()?,
        })
    }
}

/// Unvalidated PATCH. `send_at` is `None` to keep the schedule, `Some(None)` to
/// send now or `Some(Some(t))` to reschedule.
#[derive(Debug, Clone, Default)]
pub struct BroadcastPatchInput {
    pub category: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub body: Option<String>,
    pub send_at: Option<Option<String>>,
}

/// A validated PATCH with at least one field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroadcastPatch {
    pub category: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
    /// `Some(None)` clears the body (a blank one).
    pub body: Option<Option<String>>,
    pub send_now: bool,
    pub reschedule: Option<OffsetDateTime>,
}

impl BroadcastPatch {
    pub fn new(input: BroadcastPatchInput, now: OffsetDateTime) -> Result<Self, BroadcastInvalid> {
        let BroadcastPatchInput {
            category,
            title,
            summary,
            body,
            send_at,
        } = input;
        if category.is_none()
            && title.is_none()
            && summary.is_none()
            && body.is_none()
            && send_at.is_none()
        {
            return Err(BroadcastInvalid::NothingToUpdate);
        }
        if let Some(c) = &category {
            check_category(c)?;
        }
        Ok(BroadcastPatch {
            send_now: send_at == Some(None),
            category,
            title: title.as_deref().map(check_title).transpose()?,
            summary: summary.as_deref().map(check_summary).transpose()?,
            body: body.as_deref().map(check_body),
            reschedule: send_at
                .flatten()
                .as_deref()
                .map(|t| check_send_at(t, now))
                .transpose()?,
        })
    }
}

fn check_category(category: &str) -> Result<(), BroadcastInvalid> {
    if CATEGORIES.contains(&category) {
        Ok(())
    } else {
        Err(BroadcastInvalid::Category)
    }
}

fn check_title(title: &str) -> Result<String, BroadcastInvalid> {
    let title = trim_required("title", title)?;
    max_len("title", &title, 60)?;
    Ok(title)
}

fn check_summary(summary: &str) -> Result<String, BroadcastInvalid> {
    let summary = trim_required("summary", summary)?;
    max_len("summary", &summary, 120)?;
    Ok(summary)
}

/// Blank becomes `None`.
fn check_body(body: &str) -> Option<String> {
    Some(body.trim().to_owned()).filter(|b| !b.is_empty())
}

/// An RFC 3339 time that is still in the future.
fn check_send_at(send_at: &str, now: OffsetDateTime) -> Result<OffsetDateTime, BroadcastInvalid> {
    let at =
        OffsetDateTime::parse(send_at, &Rfc3339).map_err(|_| BroadcastInvalid::SendAtFormat)?;
    if at <= now {
        return Err(BroadcastInvalid::TimePassed);
    }
    Ok(at)
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;
    use crate::domain::shared::validation::ValidationKind;

    const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

    fn input() -> NewBroadcastInput {
        NewBroadcastInput {
            category: "info".into(),
            title: "  Halo  ".into(),
            summary: "Ringkas".into(),
            body: Some("   ".into()),
            send_at: None,
        }
    }

    #[test]
    fn new_trims_and_blank_body_is_none() {
        let b = NewBroadcast::new(input(), NOW).unwrap();
        assert_eq!(b.title, "Halo");
        assert_eq!(b.body, None);
    }

    #[test]
    fn new_rejects_bad_category_blank_title_and_past_time() {
        let bad = |f: fn(&mut NewBroadcastInput)| {
            let mut i = input();
            f(&mut i);
            NewBroadcast::new(i, NOW).unwrap_err()
        };
        assert_eq!(bad(|i| i.category = "x".into()), BroadcastInvalid::Category);
        assert_eq!(
            bad(|i| i.title = " ".into()),
            BroadcastInvalid::Field(Validation {
                field: "title",
                kind: ValidationKind::Blank
            })
        );
        assert_eq!(
            bad(|i| i.send_at = Some("2026-01-01T00:00:00Z".into())),
            BroadcastInvalid::TimePassed
        );
        assert_eq!(
            bad(|i| i.send_at = Some("besok".into())),
            BroadcastInvalid::SendAtFormat
        );
        let ok = NewBroadcast::new(
            NewBroadcastInput {
                send_at: Some("2026-01-01T01:00:00Z".into()),
                ..input()
            },
            NOW,
        );
        assert!(ok.is_ok());
    }

    #[test]
    fn patch_needs_a_field_and_send_at_null_means_send_now() {
        assert_eq!(
            BroadcastPatch::new(BroadcastPatchInput::default(), NOW).unwrap_err(),
            BroadcastInvalid::NothingToUpdate
        );
        let p = BroadcastPatch::new(
            BroadcastPatchInput {
                send_at: Some(None),
                ..Default::default()
            },
            NOW,
        )
        .unwrap();
        assert!(p.send_now && p.reschedule.is_none());
    }
}
