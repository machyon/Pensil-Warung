//! Argon2id password hashing (library defaults, random salt, PHC string output).

use std::sync::LazyLock;

use argon2::password_hash::phc::PasswordHash;
use argon2::{Argon2, PasswordHasher, PasswordVerifier};

use crate::application::ports::auth::{HashError, PasswordHasher as HasherPort};

/// Verified against when there is no stored hash, so timing does not reveal that.
static DUMMY_HASH: LazyLock<String> =
    LazyLock::new(|| hash_password("dummy-password").unwrap_or_default());

/// Argon2 is CPU-heavy, so both operations run on the blocking pool.
#[derive(Debug, Clone, Copy, Default)]
pub struct Argon2Hasher;

impl HasherPort for Argon2Hasher {
    async fn hash(&self, password: String) -> Result<String, HashError> {
        tokio::task::spawn_blocking(move || hash_password(&password))
            .await
            .map_err(|_| HashError)?
    }

    async fn verify(&self, password: String, stored: Option<String>) -> Result<bool, HashError> {
        let stored = stored.unwrap_or_else(|| DUMMY_HASH.clone());
        let ok = tokio::task::spawn_blocking(move || verify_password(&password, &stored))
            .await
            .map_err(|_| HashError)?;
        Ok(ok)
    }
}

/// Hashes a password into a PHC string such as `$argon2id$v=19$...`.
pub fn hash_password(password: &str) -> Result<String, HashError> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|err| {
            tracing::error!(%err, "password hashing failed");
            HashError
        })
}

/// True only when `password` matches `stored`. A malformed stored hash is false.
pub fn verify_password(password: &str, stored: &str) -> bool {
    let Ok(hash) = stored.parse::<PasswordHash>() else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &hash)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_roundtrip() {
        let hash = hash_password("rahasia123").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("rahasia123", &hash));
        assert!(!verify_password("rahasia124", &hash));
    }

    #[test]
    fn salts_differ_and_garbage_hash_is_rejected() {
        assert_ne!(
            hash_password("sama").unwrap(),
            hash_password("sama").unwrap()
        );
        assert!(!verify_password("x", "not-a-hash"));
    }
}
