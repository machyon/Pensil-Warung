//! Loads role permissions from `role_permission` once at startup.

use deadpool_postgres::Pool;

use crate::domain::auth::{Perm, Permissions};

impl Permissions {
    pub async fn load(pool: &Pool) -> Result<Self, Box<dyn std::error::Error>> {
        let client = pool.get().await?;
        let rows = client
            .query(
                "SELECT rp.role_id, p.name FROM role_permission rp \
                 JOIN permissions p ON p.id = rp.permission_id",
                &[],
            )
            .await?;
        let mut perms = Permissions::default();
        for row in rows {
            let (role_id, name): (i32, String) = (row.get(0), row.get(1));
            match Perm::from_name(&name) {
                Some(perm) => perms.grant(role_id, perm),
                None => {
                    tracing::warn!(permission = %name, "unknown permission in database, ignored")
                }
            }
        }
        Ok(perms)
    }
}
