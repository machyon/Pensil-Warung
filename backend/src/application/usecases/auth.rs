//! Register, login, Google sign-in, bearer-token checks and the role CLI.

use thiserror::Error;

use crate::application::ports::auth::{GoogleError, GoogleVerifier, PasswordHasher, TokenIssuer};
use crate::application::ports::db::{Conflict, Database, RepoError, Session};
use crate::application::ports::users::UserRepo;
use crate::domain::auth::Actor;
use crate::domain::users::{
    Login, NewIdentity, NewUser, RegisterInput, User, UserInvalid, normalize_email,
};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AuthError {
    #[error(transparent)]
    Invalid(#[from] UserInvalid),
    #[error("invalid credentials")]
    InvalidCredentials,
    /// A Google sign-in for an email that already has an account.
    #[error("email already registered")]
    EmailRegistered,
    /// A bad, expired or revoked access token.
    #[error("unauthorized")]
    Unauthorized,
    #[error("invalid google token")]
    GoogleInvalid,
    /// Hashing, signing or key fetching failed.
    #[error("internal error")]
    Internal,
    #[error("no user with that email")]
    NoSuchUser,
    #[error(transparent)]
    Repo(#[from] RepoError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

/// A signed-in user with their fresh token. `created` is for Google sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Authed {
    pub token: String,
    pub user: User,
    pub created: bool,
}

pub async fn register<D, H, T>(
    db: &D,
    hasher: &H,
    tokens: &T,
    input: RegisterInput,
) -> Result<Authed, AuthError>
where
    D: Database,
    D::Session: UserRepo,
    H: PasswordHasher,
    T: TokenIssuer,
{
    let (user, password) = NewUser::register(input)?;
    let hash = hasher
        .hash(password)
        .await
        .map_err(|_| AuthError::Internal)?;
    let login = create_user(db, &user, &NewIdentity::Password { hash }).await?;
    authed(db, tokens, login, false).await
}

pub async fn login<D, H, T>(
    db: &D,
    hasher: &H,
    tokens: &T,
    request: LoginRequest,
) -> Result<Authed, AuthError>
where
    D: Database,
    D::Session: UserRepo,
    H: PasswordHasher,
    T: TokenIssuer,
{
    let email = normalize_email(&request.email).map_err(UserInvalid::from)?;
    let found = db.session().await?.find_by_email(&email).await?;
    let (login, hash) = match found {
        Some((login, hash)) => (Some(login), hash),
        None => (None, None),
    };
    // Unknown email and Google-only accounts still pay for one verify.
    let ok = hasher
        .verify(request.password, hash)
        .await
        .map_err(|_| AuthError::Internal)?;
    let login = login.filter(|_| ok).ok_or(AuthError::InvalidCredentials)?;
    authed(db, tokens, login, false).await
}

/// No account linking: an email that already has an account must sign in the old way.
pub async fn google<D, G, T>(
    db: &D,
    google: &G,
    tokens: &T,
    id_token: &str,
) -> Result<Authed, AuthError>
where
    D: Database,
    D::Session: UserRepo,
    G: GoogleVerifier,
    T: TokenIssuer,
{
    let identity = google.verify(id_token).await.map_err(|e| match e {
        GoogleError::Invalid => AuthError::GoogleInvalid,
        GoogleError::Unavailable => AuthError::Internal,
    })?;
    let new = NewUser::google(&identity);
    let known = {
        let mut s = db.session().await?;
        let known = s.find_by_google(&identity.sub).await?;
        if known.is_none() && s.email_exists(&new.email).await? {
            return Err(AuthError::EmailRegistered);
        }
        known
    };
    match known {
        Some(login) => authed(db, tokens, login, false).await,
        None => {
            let identity = NewIdentity::Google { sub: identity.sub };
            let login = create_user(db, &new, &identity).await?;
            authed(db, tokens, login, true).await
        }
    }
}

/// Checks the bearer token and that it is still valid for the account: a missing
/// user is a deleted account, a different `token_version` means it was revoked.
pub async fn authenticate<D, T>(db: &D, tokens: &T, token: &str) -> Result<Actor, AuthError>
where
    D: Database,
    D::Session: UserRepo,
    T: TokenIssuer,
{
    let claims = tokens.verify(token).map_err(|_| AuthError::Unauthorized)?;
    let version = db
        .session()
        .await?
        .token_version(claims.sub)
        .await?
        .ok_or(RepoError::AccountGone)?;
    if version != claims.ver {
        return Err(AuthError::Unauthorized);
    }
    Ok(Actor {
        id: claims.sub,
        role_id: claims.role,
    })
}

/// Sets the role of the user with this email and returns the stored email.
pub async fn set_role<D>(db: &D, email: &str, role_id: i32) -> Result<String, AuthError>
where
    D: Database,
    D::Session: UserRepo,
{
    let stored = db.session().await?.set_role(email.trim(), role_id).await?;
    stored.ok_or(AuthError::NoSuchUser)
}

/// Inserts a user and its identity in one transaction. The generated username can
/// race with another signup, so the insert is retried once on its unique key.
async fn create_user<D>(db: &D, user: &NewUser, identity: &NewIdentity) -> Result<Login, AuthError>
where
    D: Database,
    D::Session: UserRepo,
{
    let mut attempt = 0;
    loop {
        attempt += 1;
        let mut s = db.begin().await?;
        match s.create(user, identity).await {
            Ok(login) => {
                s.commit().await?;
                return Ok(login);
            }
            Err(RepoError::Conflict(Conflict::Username)) if attempt < 2 => continue,
            Err(err) => return Err(err.into()),
        }
    }
}

async fn authed<D, T>(db: &D, tokens: &T, login: Login, created: bool) -> Result<Authed, AuthError>
where
    D: Database,
    D::Session: UserRepo,
    T: TokenIssuer,
{
    let user = db
        .session()
        .await?
        .get(login.id)
        .await?
        .ok_or(RepoError::AccountGone)?;
    let token = tokens
        .issue(login.id, login.role_id, login.token_version)
        .map_err(|_| AuthError::Internal)?;
    Ok(Authed {
        token,
        user,
        created,
    })
}
