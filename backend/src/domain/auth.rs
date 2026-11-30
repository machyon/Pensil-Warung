//! Who is calling and what their role may do. Plain data, no I/O.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;

/// The authenticated caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actor {
    pub id: Uuid,
    pub role_id: i32,
}

/// One variant per seeded `permissions.name`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Perm {
    ProductManage,
    TransactionCreate,
    TransactionRead,
    TransactionVoid,
    AnalyticsRead,
    BroadcastRead,
    BroadcastCreate,
    BroadcastUpdate,
    BroadcastCancel,
}

impl Perm {
    pub fn from_name(name: &str) -> Option<Perm> {
        Some(match name {
            "product.manage" => Perm::ProductManage,
            "transaction.create" => Perm::TransactionCreate,
            "transaction.read" => Perm::TransactionRead,
            "transaction.void" => Perm::TransactionVoid,
            "analytics.read" => Perm::AnalyticsRead,
            "broadcast.read" => Perm::BroadcastRead,
            "broadcast.create" => Perm::BroadcastCreate,
            "broadcast.update" => Perm::BroadcastUpdate,
            "broadcast.cancel" => Perm::BroadcastCancel,
            _ => return None,
        })
    }

    /// The `permissions.name` value, also what the API returns in `permissions[]`.
    pub fn name(self) -> &'static str {
        match self {
            Perm::ProductManage => "product.manage",
            Perm::TransactionCreate => "transaction.create",
            Perm::TransactionRead => "transaction.read",
            Perm::TransactionVoid => "transaction.void",
            Perm::AnalyticsRead => "analytics.read",
            Perm::BroadcastRead => "broadcast.read",
            Perm::BroadcastCreate => "broadcast.create",
            Perm::BroadcastUpdate => "broadcast.update",
            Perm::BroadcastCancel => "broadcast.cancel",
        }
    }
}

/// role id -> permissions. Read-only after startup, so changing a role's
/// permissions in the database needs a restart.
#[derive(Debug, Default)]
pub struct Permissions(HashMap<i32, HashSet<Perm>>);

impl Permissions {
    pub fn grant(&mut self, role_id: i32, perm: Perm) {
        self.0.entry(role_id).or_default().insert(perm);
    }

    pub fn has(&self, role_id: i32, perm: Perm) -> bool {
        self.0.get(&role_id).is_some_and(|set| set.contains(&perm))
    }

    /// Permission names of a role, sorted, for the `permissions[]` field of `user`.
    pub fn names(&self, role_id: i32) -> Vec<&'static str> {
        let mut names: Vec<_> = self
            .0
            .get(&role_id)
            .map(|set| set.iter().map(|p| p.name()).collect())
            .unwrap_or_default();
        names.sort_unstable();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_roundtrip() {
        for name in [
            "product.manage",
            "transaction.create",
            "transaction.read",
            "transaction.void",
            "analytics.read",
            "broadcast.read",
            "broadcast.create",
            "broadcast.update",
            "broadcast.cancel",
        ] {
            assert_eq!(Perm::from_name(name).unwrap().name(), name);
        }
        assert_eq!(Perm::from_name("nope"), None);
    }

    #[test]
    fn has_and_names_follow_the_role() {
        let mut perms = Permissions::default();
        perms.grant(1, Perm::TransactionRead);
        perms.grant(1, Perm::ProductManage);
        assert!(perms.has(1, Perm::TransactionRead));
        assert!(!perms.has(1, Perm::BroadcastCreate));
        assert!(!perms.has(99, Perm::TransactionRead));
        assert_eq!(perms.names(1), ["product.manage", "transaction.read"]);
        assert!(perms.names(99).is_empty());
    }
}
