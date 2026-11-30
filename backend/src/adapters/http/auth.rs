//! `Ctx` extractor: today's bearer-token check, plus the loaded permissions.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use super::error::AppError;
use super::state::AppState;
use crate::application::context::{Ctx, Forbidden};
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
