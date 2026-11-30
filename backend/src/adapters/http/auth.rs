//! `/auth/*` endpoints, the user DTO and the bearer extractor that builds `Ctx`.

use axum::extract::{FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::error::{AppError, ErrorCode};
use super::extract::ApiJson;
use super::response::Created;
use super::state::AppState;
use crate::application::context::{Ctx, Forbidden};
use crate::application::ports::auth::TokenIssuer;
use crate::application::ports::auth::{GoogleError, HashError, PasswordHasher, TokenError};
use crate::application::usecases::auth::{self as uc, AuthError, Authed, LoginRequest};
use crate::domain::auth::{Actor, Permissions};
use crate::domain::users::{self, MIN_PASSWORD_CHARS, RegisterInput, User, UserInvalid};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/google", post(google))
}

impl From<AuthError> for AppError {
    fn from(err: AuthError) -> Self {
        match err {
            AuthError::Invalid(e) => e.into(),
            AuthError::InvalidCredentials => AppError::new(ErrorCode::InvalidCredentials),
            AuthError::EmailRegistered => AppError::new(ErrorCode::EmailRegistered),
            AuthError::Unauthorized => AppError::unauthorized(),
            AuthError::GoogleInvalid => GoogleError::Invalid.into(),
            AuthError::Internal => AppError::internal(),
            AuthError::NoSuchUser => AppError::not_found(),
            AuthError::Repo(e) => e.into(),
        }
    }
}

impl From<UserInvalid> for AppError {
    fn from(err: UserInvalid) -> Self {
        match err {
            UserInvalid::Field(v) => v.into(),
            UserInvalid::EmailFormat => AppError::validation(
                ErrorCode::InvalidValue,
                "email",
                "Format email tidak valid.",
            ),
            UserInvalid::PasswordTooShort { field } => AppError::validation(
                ErrorCode::InvalidValue,
                field,
                format!("Kata sandi minimal {MIN_PASSWORD_CHARS} karakter."),
            ),
            UserInvalid::Username => AppError::validation(
                ErrorCode::InvalidValue,
                "username",
                "Username 3-30 karakter: huruf kecil, angka, dan garis bawah.",
            ),
            UserInvalid::DisplayName => AppError::validation(
                ErrorCode::InvalidName,
                "display_name",
                "Nama 1-50 karakter: huruf, angka, dan spasi.",
            ),
        }
    }
}

impl From<HashError> for AppError {
    fn from(_: HashError) -> Self {
        AppError::internal()
    }
}

impl From<TokenError> for AppError {
    fn from(err: TokenError) -> Self {
        match err {
            TokenError::Invalid => AppError::unauthorized(),
            TokenError::Failed => AppError::internal(),
        }
    }
}

impl From<GoogleError> for AppError {
    fn from(err: GoogleError) -> Self {
        match err {
            GoogleError::Invalid => {
                AppError::unauthorized().with_message("Token Google tidak valid.")
            }
            GoogleError::Unavailable => AppError::internal(),
        }
    }
}

/// The `user` object returned by the auth endpoints and `GET /me`.
#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub id: Uuid,
    pub display_name: String,
    pub username: String,
    pub email: String,
    /// Role name from `roles.name` ("user" or "broadcaster").
    pub role: String,
    pub permissions: Vec<&'static str>,
    pub has_password: bool,
}

impl UserResponse {
    pub fn new(user: User, perms: &Permissions) -> Self {
        UserResponse {
            id: user.id,
            display_name: user.display_name,
            username: user.username,
            email: user.email,
            role: user.role,
            permissions: perms.names(user.role_id),
            has_password: user.has_password,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct AuthResponse {
    pub(crate) token: String,
    pub(crate) user: UserResponse,
}

impl AuthResponse {
    fn new(authed: Authed, perms: &Permissions) -> Self {
        AuthResponse {
            token: authed.token,
            user: UserResponse::new(authed.user, perms),
        }
    }
}

#[derive(Deserialize)]
struct RegisterBody {
    display_name: String,
    email: String,
    password: String,
}

#[derive(Deserialize)]
struct LoginBody {
    email: String,
    password: String,
}

#[derive(Deserialize)]
struct GoogleBody {
    id_token: String,
}

#[derive(Serialize)]
struct GoogleResponse {
    token: String,
    user: UserResponse,
    created: bool,
}

async fn register(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<RegisterBody>,
) -> Result<Created<AuthResponse>, AppError> {
    let input = RegisterInput {
        display_name: body.display_name,
        email: body.email,
        password: body.password,
    };
    let authed = uc::register(&state.db, &state.hasher(), &state.tokens(), input).await?;
    Ok(Created(AuthResponse::new(authed, &state.perms)))
}

async fn login(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<LoginBody>,
) -> Result<Json<AuthResponse>, AppError> {
    let request = LoginRequest {
        email: body.email,
        password: body.password,
    };
    let authed = uc::login(&state.db, &state.hasher(), &state.tokens(), request).await?;
    Ok(Json(AuthResponse::new(authed, &state.perms)))
}

async fn google(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<GoogleBody>,
) -> Result<(StatusCode, Json<GoogleResponse>), AppError> {
    let authed = uc::google(&state.db, &state.google(), &state.tokens(), &body.id_token).await?;
    let status = if authed.created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    let created = authed.created;
    let AuthResponse { token, user } = AuthResponse::new(authed, &state.perms);
    Ok((
        status,
        Json(GoogleResponse {
            token,
            user,
            created,
        }),
    ))
}

// Helpers for `account/`, until it moves.

pub(crate) fn normalize_email(raw: &str) -> Result<String, AppError> {
    Ok(users::normalize_email(raw)?)
}

pub(crate) fn check_password_len(field: &'static str, password: &str) -> Result<(), AppError> {
    Ok(users::check_password_len(field, password)?)
}

pub(crate) fn token_for(
    state: &AppState,
    id: Uuid,
    role_id: i32,
    version: i32,
) -> Result<String, AppError> {
    Ok(state.tokens().issue(id, role_id, version)?)
}

pub(crate) async fn hash_blocking(state: &AppState, password: String) -> Result<String, AppError> {
    Ok(state.hasher().hash(password).await?)
}

/// The caller named by the `Authorization: Bearer` token. Shared by `Ctx` and
/// the `AuthUser` shim.
pub(crate) async fn authenticate(parts: &Parts, state: &AppState) -> Result<Actor, AppError> {
    let token = parts
        .headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or_else(AppError::unauthorized)?;
    Ok(uc::authenticate(&state.db, &state.tokens(), token).await?)
}

impl FromRequestParts<AppState> for Ctx {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(Ctx {
            actor: authenticate(parts, state).await?,
            perms: state.perms.clone(),
        })
    }
}

impl From<Forbidden> for AppError {
    fn from(_: Forbidden) -> Self {
        AppError::forbidden()
    }
}
