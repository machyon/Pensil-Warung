//! `Ctx` extractor: today's bearer-token check, plus the loaded permissions.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use super::error::AppError;
use super::state::AppState;
use crate::application::context::{Ctx, Forbidden};
use crate::application::ports::auth::{GoogleError, HashError, TokenError};
use crate::auth::extractor::AuthUser;
use crate::domain::auth::Actor;

impl FromRequestParts<AppState> for Ctx {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        Ok(Ctx {
            actor: Actor {
                id: user.id,
                role_id: user.role_id,
            },
            perms: state.perms.clone(),
        })
    }
}

impl From<Forbidden> for AppError {
    fn from(_: Forbidden) -> Self {
        AppError::forbidden()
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
