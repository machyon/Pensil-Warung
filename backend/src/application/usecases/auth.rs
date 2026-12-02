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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::fakes::{FakeDatabase, FakeGoogle, FakeHasher, FakeTokens};
    use crate::domain::users::{GoogleIdentity, ROLE_BROADCASTER};

    fn input(email: &str) -> RegisterInput {
        RegisterInput {
            display_name: "Siti".into(),
            email: email.into(),
            password: "rahasia123".into(),
        }
    }

    fn credentials(email: &str, password: &str) -> LoginRequest {
        LoginRequest {
            email: email.into(),
            password: password.into(),
        }
    }

    fn google_identity(email: &str) -> FakeGoogle {
        FakeGoogle(Some(GoogleIdentity {
            sub: "g-1".into(),
            email: email.into(),
            name: Some("Siti".into()),
            iat: None,
        }))
    }

    #[tokio::test]
    async fn register_creates_a_user_and_a_token() {
        let db = FakeDatabase::default();
        let authed = register(&db, &FakeHasher, &FakeTokens, input(" Siti@Example.com "))
            .await
            .unwrap();
        assert_eq!(authed.user.email, "siti@example.com");
        assert!(authed.user.has_password);
        let claims = FakeTokens.verify(&authed.token).unwrap();
        assert_eq!((claims.sub, claims.ver), (authed.user.id, 0));
    }

    #[tokio::test]
    async fn register_twice_with_one_email_is_email_taken() {
        let db = FakeDatabase::default();
        register(&db, &FakeHasher, &FakeTokens, input("siti@example.com"))
            .await
            .unwrap();
        let err = register(&db, &FakeHasher, &FakeTokens, input("SITI@example.com"))
            .await
            .unwrap_err();
        assert_eq!(err, AuthError::Repo(RepoError::Conflict(Conflict::Email)));
    }

    #[tokio::test]
    async fn login_checks_the_password() {
        let db = FakeDatabase::default();
        let made = register(&db, &FakeHasher, &FakeTokens, input("siti@example.com"))
            .await
            .unwrap();
        let ok = login(
            &db,
            &FakeHasher,
            &FakeTokens,
            credentials("Siti@example.com", "rahasia123"),
        )
        .await
        .unwrap();
        assert_eq!(ok.user.id, made.user.id);
        for (email, password) in [
            ("siti@example.com", "salah-salah"),
            ("nobody@example.com", "rahasia123"),
        ] {
            let err = login(&db, &FakeHasher, &FakeTokens, credentials(email, password))
                .await
                .unwrap_err();
            assert_eq!(err, AuthError::InvalidCredentials);
        }
    }

    #[tokio::test]
    async fn google_signs_up_then_signs_in() {
        let db = FakeDatabase::default();
        let google = google_identity("siti@example.com");
        let first = super::google(&db, &google, &FakeTokens, "t").await.unwrap();
        let second = super::google(&db, &google, &FakeTokens, "t").await.unwrap();
        assert_eq!((first.created, second.created), (true, false));
        assert_eq!(first.user.id, second.user.id);
        assert!(!first.user.has_password);
    }

    #[tokio::test]
    async fn google_with_a_password_accounts_email_is_email_registered() {
        let db = FakeDatabase::default();
        register(&db, &FakeHasher, &FakeTokens, input("siti@example.com"))
            .await
            .unwrap();
        let google = google_identity(" Siti@Example.com");
        let err = super::google(&db, &google, &FakeTokens, "t")
            .await
            .unwrap_err();
        assert_eq!(err, AuthError::EmailRegistered);
        let err = super::google(&db, &FakeGoogle(None), &FakeTokens, "t")
            .await
            .unwrap_err();
        assert_eq!(err, AuthError::GoogleInvalid);
    }

    #[tokio::test]
    async fn a_stale_token_version_is_unauthorized() {
        let db = FakeDatabase::default();
        let authed = register(&db, &FakeHasher, &FakeTokens, input("siti@example.com"))
            .await
            .unwrap();
        let actor = authenticate(&db, &FakeTokens, &authed.token).await.unwrap();
        assert_eq!(actor.id, authed.user.id);

        let stored = set_role(&db, " SITI@example.com ", ROLE_BROADCASTER)
            .await
            .unwrap();
        assert_eq!(stored, "siti@example.com");
        let err = authenticate(&db, &FakeTokens, &authed.token)
            .await
            .unwrap_err();
        assert_eq!(err, AuthError::Unauthorized);
        let err = authenticate(&db, &FakeTokens, "junk").await.unwrap_err();
        assert_eq!(err, AuthError::Unauthorized);
        let err = set_role(&db, "nobody@example.com", 1).await.unwrap_err();
        assert_eq!(err, AuthError::NoSuchUser);
    }
}
