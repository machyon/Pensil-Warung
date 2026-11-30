//! Broadcast SQL and row mapping. The `v_broadcasts` view works out at read time
//! whether a scheduled broadcast is due, so there is no scheduler.

use time::OffsetDateTime;
use tokio_postgres::{GenericClient, Row};
use uuid::Uuid;

use super::PgSession;
use crate::application::ports::broadcasts::BroadcastRepo;
use crate::application::ports::db::RepoError;
use crate::domain::broadcasts::{
    Broadcast, BroadcastPatch, BroadcastWithBody, BroadcasterDetail, BroadcasterHome, NewBroadcast,
};

/// Columns `Broadcast` reads.
const ITEM_COLUMNS: &str =
    "id, category::text AS category, title, summary, body IS NOT NULL AS has_body, shown_at";

impl From<&Row> for Broadcast {
    fn from(r: &Row) -> Self {
        Broadcast {
            id: r.get("id"),
            category: r.get("category"),
            title: r.get("title"),
            summary: r.get("summary"),
            has_body: r.get("has_body"),
            shown_at: r.get("shown_at"),
        }
    }
}

impl From<&Row> for BroadcastWithBody {
    /// The item columns plus `body`.
    fn from(r: &Row) -> Self {
        BroadcastWithBody {
            broadcast: r.into(),
            body: r.get("body"),
        }
    }
}

impl From<&Row> for BroadcasterDetail {
    /// The item columns plus `body, effective_status, created_at, created_by_name,
    /// cancelled_at, cancelled_by_name`.
    fn from(r: &Row) -> Self {
        BroadcasterDetail {
            broadcast: r.into(),
            effective_status: r.get("effective_status"),
            created_at: r.get("created_at"),
            created_by_name: r.get("created_by_name"),
            cancelled_at: r.get("cancelled_at"),
            cancelled_by_name: r.get("cancelled_by_name"),
        }
    }
}

pub(crate) async fn feed(client: &impl GenericClient) -> Result<Vec<Broadcast>, RepoError> {
    let rows = client
        .query(
            &format!(
                "SELECT {ITEM_COLUMNS} FROM v_broadcasts
                  WHERE effective_status = 'sent' ORDER BY shown_at DESC, id DESC LIMIT 5"
            ),
            &[],
        )
        .await?;
    Ok(rows.iter().map(Broadcast::from).collect())
}

pub(crate) async fn feed_one(
    client: &impl GenericClient,
    id: i32,
) -> Result<Option<BroadcastWithBody>, RepoError> {
    let row = client
        .query_opt(
            &format!(
                "SELECT {ITEM_COLUMNS}, body FROM v_broadcasts
                  WHERE id = $1 AND effective_status = 'sent'"
            ),
            &[&id],
        )
        .await?;
    Ok(row.as_ref().map(BroadcastWithBody::from))
}

/// Cancelled broadcasts are left out; scheduled ones come soonest first.
pub(crate) async fn home(
    client: &impl GenericClient,
    before: Option<(OffsetDateTime, i64)>,
    limit: i64,
) -> Result<BroadcasterHome, RepoError> {
    let recipient_count = client
        .query_one("SELECT count(*) FROM users WHERE role_id = 1", &[])
        .await?
        .get(0);
    let scheduled = client
        .query(
            &format!(
                "SELECT {ITEM_COLUMNS} FROM v_broadcasts
                  WHERE effective_status = 'scheduled' ORDER BY shown_at, id"
            ),
            &[],
        )
        .await?;
    let (at, id) = (before.map(|b| b.0), before.map(|b| b.1));
    let sent = client
        .query(
            &format!(
                "SELECT {ITEM_COLUMNS} FROM v_broadcasts
                  WHERE effective_status = 'sent'
                    AND ($1::timestamptz IS NULL OR (shown_at, id) < ($1, $2::bigint))
                  ORDER BY shown_at DESC, id DESC LIMIT $3"
            ),
            &[&at, &id, &(limit + 1)],
        )
        .await?;
    Ok(BroadcasterHome {
        recipient_count,
        scheduled: scheduled.iter().map(Broadcast::from).collect(),
        sent: sent.iter().map(Broadcast::from).collect(),
    })
}

pub(crate) async fn create(
    client: &impl GenericClient,
    user_id: Uuid,
    new: &NewBroadcast,
) -> Result<i32, RepoError> {
    let row = client
        .query_one(
            "INSERT INTO broadcasts
               (category, title, summary, body, status, scheduled_for, broadcasted_at, created_by)
             VALUES ($1::text::broadcast_category, $2, $3, $4,
                     CASE WHEN $5::timestamptz IS NULL THEN 'sent' ELSE 'scheduled' END::broadcast_status,
                     $5::timestamptz,
                     CASE WHEN $5::timestamptz IS NULL THEN now() END,
                     $6)
             RETURNING id",
            &[
                &new.category,
                &new.title,
                &new.summary,
                &new.body,
                &new.send_at,
                &user_id,
            ],
        )
        .await?;
    Ok(row.get(0))
}

pub(crate) async fn detail(
    client: &impl GenericClient,
    id: i32,
) -> Result<Option<BroadcasterDetail>, RepoError> {
    let row = client
        .query_opt(
            &format!(
                "SELECT {ITEM_COLUMNS}, body, effective_status, created_at, cancelled_at,
                        (SELECT display_name FROM users WHERE id = created_by) AS created_by_name,
                        (SELECT display_name FROM users WHERE id = cancelled_by) AS cancelled_by_name
                   FROM v_broadcasts WHERE id = $1"
            ),
            &[&id],
        )
        .await?;
    Ok(row.as_ref().map(BroadcasterDetail::from))
}

pub(crate) async fn exists(client: &impl GenericClient, id: i32) -> Result<bool, RepoError> {
    let row = client
        .query_opt("SELECT 1 FROM broadcasts WHERE id = $1", &[&id])
        .await?;
    Ok(row.is_some())
}

/// The guard also covers the moment a broadcast becomes due. Sending now keeps
/// `scheduled_for` as it was.
pub(crate) async fn update(
    client: &impl GenericClient,
    id: i32,
    patch: &BroadcastPatch,
) -> Result<bool, RepoError> {
    let n = client
        .execute(
            "UPDATE broadcasts SET
               category      = coalesce($2::text::broadcast_category, category),
               title         = coalesce($3, title),
               summary       = coalesce($4, summary),
               body          = CASE WHEN $5::boolean THEN $6 ELSE body END,
               status        = CASE WHEN $7::boolean THEN 'sent'::broadcast_status ELSE status END,
               broadcasted_at = CASE WHEN $7::boolean THEN now() ELSE broadcasted_at END,
               scheduled_for = coalesce($8::timestamptz, scheduled_for)
             WHERE id = $1 AND status = 'scheduled' AND scheduled_for > now()",
            &[
                &id,
                &patch.category,
                &patch.title,
                &patch.summary,
                &patch.body.is_some(),
                &patch.body.clone().flatten(),
                &patch.send_now,
                &patch.reschedule,
            ],
        )
        .await?;
    Ok(n > 0)
}

pub(crate) async fn cancel(
    client: &impl GenericClient,
    user_id: Uuid,
    id: i32,
) -> Result<bool, RepoError> {
    let n = client
        .execute(
            "UPDATE broadcasts SET status = 'cancelled', cancelled_at = now(), cancelled_by = $2
              WHERE id = $1 AND status = 'scheduled' AND scheduled_for > now()",
            &[&id, &user_id],
        )
        .await?;
    Ok(n > 0)
}

impl BroadcastRepo for PgSession {
    async fn feed(&mut self) -> Result<Vec<Broadcast>, RepoError> {
        feed(self.client()).await
    }

    async fn feed_one(&mut self, id: i32) -> Result<Option<BroadcastWithBody>, RepoError> {
        feed_one(self.client(), id).await
    }

    async fn home(
        &mut self,
        before: Option<(OffsetDateTime, i64)>,
        limit: i64,
    ) -> Result<BroadcasterHome, RepoError> {
        home(self.client(), before, limit).await
    }

    async fn create(&mut self, user: Uuid, new: &NewBroadcast) -> Result<i32, RepoError> {
        create(self.client(), user, new).await
    }

    async fn detail(&mut self, id: i32) -> Result<Option<BroadcasterDetail>, RepoError> {
        detail(self.client(), id).await
    }

    async fn exists(&mut self, id: i32) -> Result<bool, RepoError> {
        exists(self.client(), id).await
    }

    async fn update(&mut self, id: i32, patch: &BroadcastPatch) -> Result<bool, RepoError> {
        update(self.client(), id, patch).await
    }

    async fn cancel(&mut self, user: Uuid, id: i32) -> Result<bool, RepoError> {
        cancel(self.client(), user, id).await
    }
}
