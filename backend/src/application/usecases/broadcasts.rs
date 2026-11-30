//! Broadcast use cases: the user feed and the broadcaster screens.

use thiserror::Error;
use time::OffsetDateTime;

use crate::application::context::{Ctx, Forbidden};
use crate::application::ports::broadcasts::BroadcastRepo;
use crate::application::ports::clock::Clock;
use crate::application::ports::db::{Database, RepoError};
use crate::domain::auth::Perm;
use crate::domain::broadcasts::{
    Broadcast, BroadcastInvalid, BroadcastPatch, BroadcastPatchInput, BroadcastWithBody,
    BroadcasterDetail, BroadcasterHome, NewBroadcast, NewBroadcastInput,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BroadcastError {
    #[error(transparent)]
    Invalid(#[from] BroadcastInvalid),
    #[error("forbidden")]
    Forbidden,
    /// The cursor could not be decoded (by the caller-supplied decoder).
    #[error("invalid cursor")]
    InvalidCursor,
    #[error("broadcast not found")]
    NotFound,
    /// Already sent, cancelled or became due.
    #[error("broadcast can no longer be changed")]
    NotEditable,
    #[error(transparent)]
    Repo(#[from] RepoError),
}

impl From<Forbidden> for BroadcastError {
    fn from(_: Forbidden) -> Self {
        BroadcastError::Forbidden
    }
}

/// The latest sent broadcasts, for every user.
pub async fn feed<D>(db: &D, ctx: &Ctx) -> Result<Vec<Broadcast>, BroadcastError>
where
    D: Database,
    D::Session: BroadcastRepo,
{
    ctx.require(Perm::BroadcastRead)?;
    Ok(db.session().await?.feed().await?)
}

pub async fn feed_one<D>(db: &D, ctx: &Ctx, id: i32) -> Result<BroadcastWithBody, BroadcastError>
where
    D: Database,
    D::Session: BroadcastRepo,
{
    ctx.require(Perm::BroadcastRead)?;
    let found = db.session().await?.feed_one(id).await?;
    found.ok_or(BroadcastError::NotFound)
}

/// Every scheduled broadcast and a page (`limit + 1` rows) of sent ones.
/// `decode` turns the raw cursor into `(shown_at, id)`; it runs after the permission check.
pub async fn home<D>(
    db: &D,
    ctx: &Ctx,
    cursor: Option<&str>,
    decode: impl FnOnce(&str) -> Result<(OffsetDateTime, i64), BroadcastError>,
    limit: i64,
) -> Result<BroadcasterHome, BroadcastError>
where
    D: Database,
    D::Session: BroadcastRepo,
{
    ctx.require(Perm::BroadcastCreate)?;
    let before = cursor.map(decode).transpose()?;
    Ok(db.session().await?.home(before, limit).await?)
}

pub async fn create<D>(
    db: &D,
    clock: &impl Clock,
    ctx: &Ctx,
    input: NewBroadcastInput,
) -> Result<BroadcasterDetail, BroadcastError>
where
    D: Database,
    D::Session: BroadcastRepo,
{
    ctx.require(Perm::BroadcastCreate)?;
    let new = NewBroadcast::new(input, clock.now())?;
    let mut s = db.session().await?;
    let id = s.create(ctx.actor.id, &new).await?;
    let made = s.detail(id).await?;
    made.ok_or_else(|| RepoError::Other("created broadcast not found".into()).into())
}

pub async fn detail<D>(db: &D, ctx: &Ctx, id: i32) -> Result<BroadcasterDetail, BroadcastError>
where
    D: Database,
    D::Session: BroadcastRepo,
{
    ctx.require(Perm::BroadcastCreate)?;
    let found = db.session().await?.detail(id).await?;
    found.ok_or(BroadcastError::NotFound)
}

pub async fn update<D>(
    db: &D,
    clock: &impl Clock,
    ctx: &Ctx,
    id: i32,
    input: BroadcastPatchInput,
) -> Result<BroadcasterDetail, BroadcastError>
where
    D: Database,
    D::Session: BroadcastRepo,
{
    ctx.require(Perm::BroadcastUpdate)?;
    let patch = BroadcastPatch::new(input, clock.now())?;
    let mut s = db.session().await?;
    if !s.update(id, &patch).await? {
        return Err(not_editable(&mut s, id).await);
    }
    s.detail(id).await?.ok_or(BroadcastError::NotFound)
}

pub async fn cancel<D>(db: &D, ctx: &Ctx, id: i32) -> Result<BroadcasterDetail, BroadcastError>
where
    D: Database,
    D::Session: BroadcastRepo,
{
    ctx.require(Perm::BroadcastCancel)?;
    let mut s = db.session().await?;
    if !s.cancel(ctx.actor.id, id).await? {
        return Err(not_editable(&mut s, id).await);
    }
    s.detail(id).await?.ok_or(BroadcastError::NotFound)
}

/// Why an update or cancel matched nothing: no such broadcast, or it is locked.
async fn not_editable(s: &mut impl BroadcastRepo, id: i32) -> BroadcastError {
    match s.exists(id).await {
        Ok(true) => BroadcastError::NotEditable,
        Ok(false) => BroadcastError::NotFound,
        Err(e) => e.into(),
    }
}
