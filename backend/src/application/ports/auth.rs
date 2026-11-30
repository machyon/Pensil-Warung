//! Password hashing, access tokens and Google sign-in, implemented by infrastructure.

use std::future::Future;

use uuid::Uuid;

use crate::domain::users::GoogleIdentity;

/// Hashing or verifying could not run (not a wrong password).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HashError;

pub trait PasswordHasher: Send + Sync {
    fn hash(&self, password: String) -> impl Future<Output = Result<String, HashError>> + Send;

    /// True only when `password` matches `stored`. With `stored: None` (no such
    /// account) it still does the work of a real check, so timing does not give
    /// the account away, and returns false.
    fn verify(
        &self,
        password: String,
        stored: Option<String>,
    ) -> impl Future<Output = Result<bool, HashError>> + Send;
}

/// What a valid token says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenClaims {
    pub sub: Uuid,
    pub role: i32,
    pub ver: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenError {
    /// Bad signature, expired, malformed.
    Invalid,
    /// Signing failed.
    Failed,
}

pub trait TokenIssuer: Send + Sync {
    fn issue(&self, user: Uuid, role_id: i32, version: i32) -> Result<String, TokenError>;
    fn verify(&self, token: &str) -> Result<TokenClaims, TokenError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoogleError {
    /// Bad signature, audience, issuer, expiry or unverified email.
    Invalid,
    /// The signing keys could not be fetched.
    Unavailable,
}

pub trait GoogleVerifier: Send + Sync {
    fn verify(
        &self,
        id_token: &str,
    ) -> impl Future<Output = Result<GoogleIdentity, GoogleError>> + Send;
}
