//! Broadcast storage port, implemented by the database session.

use std::future::Future;

use time::OffsetDateTime;
use uuid::Uuid;

use super::db::RepoError;
use crate::domain::broadcasts::{
    Broadcast, BroadcastPatch, BroadcastWithBody, BroadcasterDetail, BroadcasterHome, NewBroadcast,
};

/// Feed reads are global (no user scoping); that is the documented exception.
pub trait BroadcastRepo: Send {
    /// The latest 5 broadcasts that count as sent.
    fn feed(&mut self) -> impl Future<Output = Result<Vec<Broadcast>, RepoError>> + Send;

    /// One broadcast with its body; `None` unless it counts as sent.
    fn feed_one(
        &mut self,
        id: i32,
    ) -> impl Future<Output = Result<Option<BroadcastWithBody>, RepoError>> + Send;

    /// Every scheduled broadcast and a page of sent ones (`limit + 1` rows) older than `before`.
    fn home(
        &mut self,
        before: Option<(OffsetDateTime, i64)>,
        limit: i64,
    ) -> impl Future<Output = Result<BroadcasterHome, RepoError>> + Send;

    /// Inserts a broadcast, sent now or scheduled, and returns its id.
    fn create(
        &mut self,
        user: Uuid,
        new: &NewBroadcast,
    ) -> impl Future<Output = Result<i32, RepoError>> + Send;

    /// Any broadcast, whatever its status.
    fn detail(
        &mut self,
        id: i32,
    ) -> impl Future<Output = Result<Option<BroadcasterDetail>, RepoError>> + Send;

    fn exists(&mut self, id: i32) -> impl Future<Output = Result<bool, RepoError>> + Send;

    /// Changes a scheduled, not yet due broadcast. `false` if none matched.
    fn update(
        &mut self,
        id: i32,
        patch: &BroadcastPatch,
    ) -> impl Future<Output = Result<bool, RepoError>> + Send;

    /// Cancels a scheduled, not yet due broadcast. `false` if none matched.
    fn cancel(
        &mut self,
        user: Uuid,
        id: i32,
    ) -> impl Future<Output = Result<bool, RepoError>> + Send;
}
