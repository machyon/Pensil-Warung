//! `/me` endpoints. The PATCH routes return the updated user, the same shape as
//! `GET /me`; `/me/email` and `/me/password` return the login body with a fresh token.

use axum::extract::State;
use axum::routing::{get, patch, put};
use axum::{Json, Router};
use serde::Deserialize;

use super::auth::{AuthResponse, UserResponse};
use super::error::{AppError, ErrorCode};
use super::extract::ApiJson;
use super::response::NoContent;
use super::state::AppState;
use crate::application::context::Ctx;
use crate::application::usecases::account::{self as uc, AccountError};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me", get(me).delete(delete_me))
        .route("/me/username", patch(set_username))
        .route("/me/display-name", patch(set_display_name))
        .route("/me/email", patch(set_email))
        .route("/me/password", put(set_password))
}

impl From<AccountError> for AppError {
    fn from(err: AccountError) -> Self {
        match err {
            AccountError::Invalid(e) => e.into(),
            AccountError::GoogleAccount => AppError::new(ErrorCode::GoogleAccount),
            AccountError::WrongPassword => AppError::new(ErrorCode::InvalidCredentials)
                .with_message("Kata sandi saat ini salah."),
            AccountError::PasswordRequired => AppError::validation(
                ErrorCode::InvalidValue,
                "current_password",
                "Kata sandi saat ini wajib diisi.",
            ),
            AccountError::ReauthRequired => AppError::new(ErrorCode::ReauthRequired),
            AccountError::Internal => AppError::internal(),
            AccountError::Repo(e) => e.into(),
        }
    }
}

#[derive(Deserialize)]
struct UsernameBody {
    username: String,
}

#[derive(Deserialize)]
struct DisplayNameBody {
    display_name: String,
}

#[derive(Deserialize)]
struct EmailBody {
    email: String,
    current_password: String,
}

#[derive(Deserialize)]
struct PasswordBody {
    current_password: String,
    new_password: String,
}

#[derive(Deserialize)]
struct DeleteBody {
    current_password: Option<String>,
    id_token: Option<String>,
}

async fn me(State(state): State<AppState>, ctx: Ctx) -> Result<Json<UserResponse>, AppError> {
    let user = uc::me(&state.db, &ctx).await?;
    Ok(Json(UserResponse::new(user, &state.perms)))
}

async fn set_username(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiJson(body): ApiJson<UsernameBody>,
) -> Result<Json<UserResponse>, AppError> {
    let user = uc::set_username(&state.db, &ctx, &body.username).await?;
    Ok(Json(UserResponse::new(user, &state.perms)))
}

async fn set_display_name(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiJson(body): ApiJson<DisplayNameBody>,
) -> Result<Json<UserResponse>, AppError> {
    let user = uc::set_display_name(&state.db, &ctx, &body.display_name).await?;
    Ok(Json(UserResponse::new(user, &state.perms)))
}

async fn set_email(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiJson(body): ApiJson<EmailBody>,
) -> Result<Json<AuthResponse>, AppError> {
    let (hasher, tokens) = (state.hasher(), state.tokens());
    let current = body.current_password;
    let authed = uc::set_email(&state.db, &hasher, &tokens, &ctx, &body.email, current).await?;
    Ok(Json(AuthResponse::new(authed, &state.perms)))
}

async fn set_password(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiJson(body): ApiJson<PasswordBody>,
) -> Result<Json<AuthResponse>, AppError> {
    let (hasher, tokens) = (state.hasher(), state.tokens());
    let (current, new) = (body.current_password, body.new_password);
    let authed = uc::set_password(&state.db, &hasher, &tokens, &ctx, current, new).await?;
    Ok(Json(AuthResponse::new(authed, &state.perms)))
}

async fn delete_me(
    State(state): State<AppState>,
    ctx: Ctx,
    ApiJson(body): ApiJson<DeleteBody>,
) -> Result<NoContent, AppError> {
    let (hasher, google) = (state.hasher(), state.google());
    let (password, id_token) = (body.current_password, body.id_token);
    uc::delete(
        &state.db,
        &hasher,
        &google,
        &state.clock,
        &ctx,
        password,
        id_token,
    )
    .await?;
    Ok(NoContent)
}
