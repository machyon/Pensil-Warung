//! Reversible stand-ins for hashing, tokens and Google verification.

use uuid::Uuid;

use crate::application::ports::auth::{
    GoogleError, GoogleVerifier, HashError, PasswordHasher, TokenClaims, TokenError, TokenIssuer,
};
use crate::domain::users::GoogleIdentity;

/// The "hash" of `pw` is `hash:pw`.
pub struct FakeHasher;

impl PasswordHasher for FakeHasher {
    async fn hash(&self, password: String) -> Result<String, HashError> {
        Ok(format!("hash:{password}"))
    }

    async fn verify(&self, password: String, stored: Option<String>) -> Result<bool, HashError> {
        Ok(stored.is_some_and(|s| s == format!("hash:{password}")))
    }
}

/// A token is `id|role|version`.
pub struct FakeTokens;

impl TokenIssuer for FakeTokens {
    fn issue(&self, user: Uuid, role_id: i32, version: i32) -> Result<String, TokenError> {
        Ok(format!("{user}|{role_id}|{version}"))
    }

    fn verify(&self, token: &str) -> Result<TokenClaims, TokenError> {
        let mut parts = token.split('|');
        let mut next = || parts.next().ok_or(TokenError::Invalid);
        let sub = next()?.parse().map_err(|_| TokenError::Invalid)?;
        let role = next()?.parse().map_err(|_| TokenError::Invalid)?;
        let ver = next()?.parse().map_err(|_| TokenError::Invalid)?;
        Ok(TokenClaims { sub, role, ver })
    }
}

/// Accepts any token and says it belongs to this identity; `None` rejects every token.
pub struct FakeGoogle(pub Option<GoogleIdentity>);

impl GoogleVerifier for FakeGoogle {
    async fn verify(&self, _id_token: &str) -> Result<GoogleIdentity, GoogleError> {
        self.0.clone().ok_or(GoogleError::Invalid)
    }
}
