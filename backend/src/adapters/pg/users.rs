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
}
