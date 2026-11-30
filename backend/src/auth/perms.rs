//! Shim: `Perm`/`Permissions` live in `domain::auth`, the loader in
//! `adapters::pg::permissions`. Only the `AuthUser` check stays here until the
//! handlers use `Ctx`.

pub use crate::domain::auth::{Perm, Permissions};

use super::extractor::AuthUser;
use crate::error::AppError;

impl Permissions {
    /// 403 `forbidden` unless the user's role holds `perm`.
    pub fn require(&self, user: &AuthUser, perm: Perm) -> Result<(), AppError> {
        if self.has(user.role_id, perm) {
            Ok(())
        } else {
            Err(AppError::forbidden())
        }
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::error::ErrorCode;

    #[test]
    fn require_checks_the_role() {
        let mut perms = Permissions::default();
        perms.grant(1, Perm::TransactionRead);
        let user = |role_id| AuthUser {
            id: Uuid::new_v4(),
            role_id,
        };
        assert!(perms.require(&user(1), Perm::TransactionRead).is_ok());
        let err = perms.require(&user(1), Perm::BroadcastCreate).unwrap_err();
        assert_eq!(err.code(), ErrorCode::Forbidden);
        assert!(perms.require(&user(99), Perm::TransactionRead).is_err());
    }
}
