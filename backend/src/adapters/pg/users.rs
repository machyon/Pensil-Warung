//! User and login-identity SQL.

use tokio_postgres::GenericClient;
use uuid::Uuid;

use super::PgSession;
use crate::application::ports::db::RepoError;
use crate::application::ports::users::UserRepo;
use crate::domain::users::{Login, NewIdentity, NewUser, User};

/// Inserts a user and its login identity. New users start at `token_version` 0.
pub(crate) async fn create(
    client: &impl GenericClient,
    user: &NewUser,
    identity: &NewIdentity,
) -> Result<Login, RepoError> {
    let row = client
        .query_one(
            "INSERT INTO users (email, display_name) VALUES ($1, $2)
             RETURNING id, role_id",
            &[&user.email, &user.display_name],
        )
        .await?;
    let id: Uuid = row.get("id");
    let (provider, provider_user_id, password_hash) = match identity {
        NewIdentity::Password { hash } => ("password", None, Some(hash.as_str())),
        NewIdentity::Google { sub } => ("google", Some(sub.as_str()), None),
    };
    client
        .execute(
            "INSERT INTO auth_identities (user_id, provider, provider_user_id, password_hash)
             VALUES ($1, $2::text::auth_provider, $3, $4)",
            &[&id, &provider, &provider_user_id, &password_hash],
        )
        .await?;
    Ok(Login {
        id,
        role_id: row.get("role_id"),
        token_version: 0,
    })
}

pub(crate) async fn get(client: &impl GenericClient, id: Uuid) -> Result<Option<User>, RepoError> {
    let row = client
        .query_opt(
            "SELECT u.display_name, u.username, u.email, u.role_id, r.name AS role,
                    EXISTS (SELECT 1 FROM auth_identities a
                             WHERE a.user_id = u.id AND a.provider = 'password') AS has_password
               FROM users u JOIN roles r ON r.id = u.role_id
              WHERE u.id = $1",
            &[&id],
        )
        .await?;
    Ok(row.map(|row| User {
        id,
        display_name: row.get("display_name"),
        username: row.get("username"),
        email: row.get("email"),
        role_id: row.get("role_id"),
        role: row.get("role"),
        has_password: row.get("has_password"),
    }))
}

pub(crate) async fn find_by_email(
    client: &impl GenericClient,
    email: &str,
) -> Result<Option<(Login, Option<String>)>, RepoError> {
    let row = client
        .query_opt(
            "SELECT u.id, u.role_id, u.token_version, a.password_hash
               FROM users u
               LEFT JOIN auth_identities a ON a.user_id = u.id AND a.provider = 'password'
              WHERE u.email = $1",
            &[&email],
        )
        .await?;
    Ok(row.map(|r| {
        let login = Login {
            id: r.get("id"),
            role_id: r.get("role_id"),
            token_version: r.get("token_version"),
        };
        (login, r.get("password_hash"))
    }))
}

pub(crate) async fn find_by_google(
    client: &impl GenericClient,
    sub: &str,
) -> Result<Option<Login>, RepoError> {
    let row = client
        .query_opt(
            "SELECT u.id, u.role_id, u.token_version FROM auth_identities a JOIN users u ON u.id = a.user_id
              WHERE a.provider = 'google' AND a.provider_user_id = $1",
            &[&sub],
        )
        .await?;
    Ok(row.map(|r| Login {
        id: r.get("id"),
        role_id: r.get("role_id"),
        token_version: r.get("token_version"),
    }))
}

pub(crate) async fn email_exists(
    client: &impl GenericClient,
    email: &str,
) -> Result<bool, RepoError> {
    Ok(client
        .query_opt("SELECT 1 FROM users WHERE email = $1", &[&email])
        .await?
        .is_some())
}

/// One PK lookup, used on every authenticated request.
pub(crate) async fn token_version(
    client: &impl GenericClient,
    id: Uuid,
) -> Result<Option<i32>, RepoError> {
    let row = client
        .query_opt("SELECT token_version FROM users WHERE id = $1", &[&id])
        .await?;
    Ok(row.map(|r| r.get(0)))
}

pub(crate) async fn set_role(
    client: &impl GenericClient,
    email: &str,
    role_id: i32,
) -> Result<Option<String>, RepoError> {
    let row = client
        .query_opt(
            "UPDATE users SET role_id = $2, token_version = token_version + 1
              WHERE email = lower($1) RETURNING email",
            &[&email, &role_id],
        )
        .await?;
    Ok(row.map(|r| r.get(0)))
}

pub(crate) async fn set_username(
    client: &impl GenericClient,
    id: Uuid,
    username: &str,
) -> Result<bool, RepoError> {
    let n = client
        .execute(
            "UPDATE users SET username = $1 WHERE id = $2",
            &[&username, &id],
        )
        .await?;
    Ok(n > 0)
}

pub(crate) async fn set_display_name(
    client: &impl GenericClient,
    id: Uuid,
    name: &str,
) -> Result<bool, RepoError> {
    let n = client
        .execute(
            "UPDATE users SET display_name = $1 WHERE id = $2",
            &[&name, &id],
        )
        .await?;
    Ok(n > 0)
}

pub(crate) async fn password_hash(
    client: &impl GenericClient,
    id: Uuid,
) -> Result<Option<Option<String>>, RepoError> {
    let row = client
        .query_opt(
            "SELECT a.password_hash
               FROM users u
               LEFT JOIN auth_identities a ON a.user_id = u.id AND a.provider = 'password'
              WHERE u.id = $1",
            &[&id],
        )
        .await?;
    Ok(row.map(|r| r.get("password_hash")))
}

pub(crate) async fn set_email(
    client: &impl GenericClient,
    id: Uuid,
    email: &str,
) -> Result<Option<Login>, RepoError> {
    let row = client
        .query_opt(
            "UPDATE users SET email = $1, token_version = token_version + 1
              WHERE id = $2 RETURNING token_version, role_id",
            &[&email, &id],
        )
        .await?;
    Ok(row.map(|r| login(id, &r)))
}

pub(crate) async fn set_password(
    client: &impl GenericClient,
    id: Uuid,
    hash: &str,
) -> Result<Option<Login>, RepoError> {
    let row = client
        .query_opt(
            "WITH p AS (UPDATE auth_identities SET password_hash = $1
                          WHERE user_id = $2 AND provider = 'password' RETURNING 1)
             UPDATE users SET token_version = token_version + 1
              WHERE id = $2 AND EXISTS (SELECT 1 FROM p)
          RETURNING token_version, role_id",
            &[&hash, &id],
        )
        .await?;
    Ok(row.map(|r| login(id, &r)))
}

fn login(id: Uuid, row: &tokio_postgres::Row) -> Login {
    Login {
        id,
        role_id: row.get("role_id"),
        token_version: row.get("token_version"),
    }
}

pub(crate) async fn has_google(
    client: &impl GenericClient,
    id: Uuid,
    sub: &str,
) -> Result<bool, RepoError> {
    Ok(client
        .query_opt(
            "SELECT 1 FROM auth_identities
              WHERE user_id = $1 AND provider = 'google' AND provider_user_id = $2",
            &[&id, &sub],
        )
        .await?
        .is_some())
}

pub(crate) async fn delete(client: &impl GenericClient, id: Uuid) -> Result<(), RepoError> {
    client
        .execute("DELETE FROM users WHERE id = $1", &[&id])
        .await?;
    Ok(())
}

impl UserRepo for PgSession {
    async fn create(&mut self, user: &NewUser, identity: &NewIdentity) -> Result<Login, RepoError> {
        create(self.client(), user, identity).await
    }

    async fn get(&mut self, id: Uuid) -> Result<Option<User>, RepoError> {
        get(self.client(), id).await
    }

    async fn find_by_email(
        &mut self,
        email: &str,
    ) -> Result<Option<(Login, Option<String>)>, RepoError> {
        find_by_email(self.client(), email).await
    }

    async fn find_by_google(&mut self, sub: &str) -> Result<Option<Login>, RepoError> {
        find_by_google(self.client(), sub).await
    }

    async fn email_exists(&mut self, email: &str) -> Result<bool, RepoError> {
        email_exists(self.client(), email).await
    }

    async fn token_version(&mut self, id: Uuid) -> Result<Option<i32>, RepoError> {
        token_version(self.client(), id).await
    }

    async fn set_role(&mut self, email: &str, role_id: i32) -> Result<Option<String>, RepoError> {
        set_role(self.client(), email, role_id).await
    }

    async fn set_username(&mut self, id: Uuid, username: &str) -> Result<bool, RepoError> {
        set_username(self.client(), id, username).await
    }

    async fn set_display_name(&mut self, id: Uuid, name: &str) -> Result<bool, RepoError> {
        set_display_name(self.client(), id, name).await
    }

    async fn password_hash(&mut self, id: Uuid) -> Result<Option<Option<String>>, RepoError> {
        password_hash(self.client(), id).await
    }

    async fn set_email(&mut self, id: Uuid, email: &str) -> Result<Option<Login>, RepoError> {
        set_email(self.client(), id, email).await
    }

    async fn set_password(&mut self, id: Uuid, hash: &str) -> Result<Option<Login>, RepoError> {
        set_password(self.client(), id, hash).await
    }

    async fn has_google(&mut self, id: Uuid, sub: &str) -> Result<bool, RepoError> {
        has_google(self.client(), id, sub).await
    }

    async fn delete(&mut self, id: Uuid) -> Result<(), RepoError> {
        delete(self.client(), id).await
    }
}
