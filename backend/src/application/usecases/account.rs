//! The signed-in user's own account: profile, username, email, password, deletion.

use thiserror::Error;

use crate::application::context::Ctx;
use crate::application::ports::auth::{GoogleError, GoogleVerifier, PasswordHasher, TokenIssuer};
use crate::application::ports::clock::Clock;
use crate::application::ports::db::{Database, RepoError};
use crate::application::ports::users::UserRepo;
use crate::application::usecases::auth::Authed;
use crate::domain::shared::validation::max_len;
use crate::domain::users::{
    Login, User, UserInvalid, check_email, check_password_len, check_username, clean_display_name,
};

/// A Google token older than this (or issued this far in the future) is not a fresh sign-in.
const REAUTH_WINDOW_SECS: i64 = 300;
const REAUTH_SKEW_SECS: i64 = 60;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AccountError {
    #[error(transparent)]
    Invalid(#[from] UserInvalid),
    /// A Google-only account has no password to change or confirm with.
    #[error("google account")]
    GoogleAccount,
    #[error("wrong current password")]
    WrongPassword,
    /// Deleting a password account needs `current_password`.
    #[error("current password required")]
    PasswordRequired,
    #[error("recent google sign-in required")]
    ReauthRequired,
    /// Hashing, signing or key fetching failed.
    #[error("internal error")]
    Internal,
    #[error(transparent)]
    Repo(#[from] RepoError),
}

async fn load(s: &mut impl UserRepo, ctx: &Ctx) -> Result<User, AccountError> {
    let user = s.get(ctx.actor.id).await?;
    Ok(user.ok_or(RepoError::AccountGone)?)
}

pub async fn me<D>(db: &D, ctx: &Ctx) -> Result<User, AccountError>
where
    D: Database,
    D::Session: UserRepo,
{
    load(&mut db.session().await?, ctx).await
}

pub async fn set_username<D>(db: &D, ctx: &Ctx, username: &str) -> Result<User, AccountError>
where
    D: Database,
    D::Session: UserRepo,
{
    check_username(username)?;
    let mut s = db.session().await?;
    if !s.set_username(ctx.actor.id, username).await? {
        return Err(RepoError::AccountGone.into());
    }
    load(&mut s, ctx).await
}

pub async fn set_display_name<D>(db: &D, ctx: &Ctx, name: &str) -> Result<User, AccountError>
where
    D: Database,
    D::Session: UserRepo,
{
    let name = clean_display_name(name)?;
    let mut s = db.session().await?;
    if !s.set_display_name(ctx.actor.id, &name).await? {
        return Err(RepoError::AccountGone.into());
    }
    load(&mut s, ctx).await
}

fn check_current_len(current: &str) -> Result<(), AccountError> {
    Ok(max_len("current_password", current, 128).map_err(UserInvalid::from)?)
}

async fn confirm<H: PasswordHasher>(
    hasher: &H,
    current: String,
    hash: String,
) -> Result<(), AccountError> {
    let ok = hasher
        .verify(current, Some(hash))
        .await
        .map_err(|_| AccountError::Internal)?;
    if ok {
        Ok(())
    } else {
        Err(AccountError::WrongPassword)
    }
}

/// Google-only users get `GoogleAccount`, a wrong password `WrongPassword`.
async fn check_current_password<H: PasswordHasher>(
    s: &mut impl UserRepo,
    hasher: &H,
    ctx: &Ctx,
    current: String,
) -> Result<(), AccountError> {
    check_current_len(&current)?;
    let hash = s
        .password_hash(ctx.actor.id)
        .await?
        .ok_or(RepoError::AccountGone)?
        .ok_or(AccountError::GoogleAccount)?;
    confirm(hasher, current, hash).await
}

/// The login body for a credential change: the token carries the bumped `token_version`.
async fn fresh_auth<T: TokenIssuer>(
    s: &mut impl UserRepo,
    tokens: &T,
    ctx: &Ctx,
    login: Option<Login>,
) -> Result<Authed, AccountError> {
    let login = login.ok_or(RepoError::AccountGone)?;
    let token = tokens
        .issue(login.id, login.role_id, login.token_version)
        .map_err(|_| AccountError::Internal)?;
    let user = load(s, ctx).await?;
    Ok(Authed {
        token,
        user,
        created: false,
    })
}

pub async fn set_email<D, H, T>(
    db: &D,
    hasher: &H,
    tokens: &T,
    ctx: &Ctx,
    email: &str,
    current_password: String,
) -> Result<Authed, AccountError>
where
    D: Database,
    D::Session: UserRepo,
    H: PasswordHasher,
    T: TokenIssuer,
{
    let email = check_email(email)?;
    let mut s = db.session().await?;
    check_current_password(&mut s, hasher, ctx, current_password).await?;
    let login = s.set_email(ctx.actor.id, &email).await?;
    fresh_auth(&mut s, tokens, ctx, login).await
}

pub async fn set_password<D, H, T>(
    db: &D,
    hasher: &H,
    tokens: &T,
    ctx: &Ctx,
    current_password: String,
    new_password: String,
) -> Result<Authed, AccountError>
where
    D: Database,
    D::Session: UserRepo,
    H: PasswordHasher,
    T: TokenIssuer,
{
    check_password_len("new_password", &new_password)?;
    let mut s = db.session().await?;
    check_current_password(&mut s, hasher, ctx, current_password).await?;
    let hash = hasher
        .hash(new_password)
        .await
        .map_err(|_| AccountError::Internal)?;
    let login = s.set_password(ctx.actor.id, &hash).await?;
    fresh_auth(&mut s, tokens, ctx, login).await
}

/// Password users confirm with `current_password`, Google-only users with a fresh `id_token`.
pub async fn delete<D, H, G, C>(
    db: &D,
    hasher: &H,
    google: &G,
    clock: &C,
    ctx: &Ctx,
    current_password: Option<String>,
    id_token: Option<String>,
) -> Result<(), AccountError>
where
    D: Database,
    D::Session: UserRepo,
    H: PasswordHasher,
    G: GoogleVerifier,
    C: Clock,
{
    let id = ctx.actor.id;
    let mut s = db.session().await?;
    match s.password_hash(id).await?.ok_or(RepoError::AccountGone)? {
        Some(hash) => {
            let password = current_password.ok_or(AccountError::PasswordRequired)?;
            check_current_len(&password)?;
            confirm(hasher, password, hash).await?;
        }
        None => {
            let token = id_token.ok_or(AccountError::ReauthRequired)?;
            let identity = google.verify(&token).await.map_err(|e| match e {
                GoogleError::Invalid => AccountError::ReauthRequired,
                GoogleError::Unavailable => AccountError::Internal,
            })?;
            let issued = identity.iat.ok_or(AccountError::ReauthRequired)?;
            let age = clock.now().unix_timestamp() - issued;
            let mine = s.has_google(id, &identity.sub).await?;
            if !mine || !(-REAUTH_SKEW_SECS..=REAUTH_WINDOW_SECS).contains(&age) {
                return Err(AccountError::ReauthRequired);
            }
        }
    }
    Ok(s.delete(id).await?)
}
