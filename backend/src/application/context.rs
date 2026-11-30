//! Who is calling and what they may do, passed to every use case.

use std::sync::Arc;

use crate::domain::auth::{Actor, Perm, Permissions};

#[derive(Debug, Clone)]
pub struct Ctx {
    pub actor: Actor,
    pub perms: Arc<Permissions>,
}

/// The caller's role lacks the permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forbidden;

impl Ctx {
    pub fn require(&self, perm: Perm) -> Result<(), Forbidden> {
        if self.perms.has(self.actor.role_id, perm) {
            Ok(())
        } else {
            Err(Forbidden)
        }
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn require_checks_the_actors_role() {
        let mut perms = Permissions::default();
        perms.grant(1, Perm::TransactionRead);
        let perms = Arc::new(perms);
        let ctx = |role_id| Ctx {
            actor: Actor {
                id: Uuid::new_v4(),
                role_id,
            },
            perms: perms.clone(),
        };
        assert_eq!(ctx(1).require(Perm::TransactionRead), Ok(()));
        assert_eq!(ctx(1).require(Perm::BroadcastCreate), Err(Forbidden));
        assert_eq!(ctx(99).require(Perm::TransactionRead), Err(Forbidden));
    }
}
