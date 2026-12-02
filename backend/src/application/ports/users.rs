//! User storage port, implemented by the database session.

use std::future::Future;

use uuid::Uuid;

use super::db::RepoError;
use crate::domain::users::{Login, NewIdentity, NewUser, User};

pub trait UserRepo: Send {
    /// Inserts the user and its login identity (call inside a transaction). Returns
    /// the new id and role id. A taken email or username is `RepoError::Conflict`.
    fn create(
        &mut self,
        user: &NewUser,
        identity: &NewIdentity,
    ) -> impl Future<Output = Result<Login, RepoError>> + Send;

    fn get(&mut self, id: Uuid) -> impl Future<Output = Result<Option<User>, RepoError>> + Send;

    /// By (normalized) email, with the password hash if the user has one.
    fn find_by_email(
        &mut self,
        email: &str,
    ) -> impl Future<Output = Result<Option<(Login, Option<String>)>, RepoError>> + Send;

    fn find_by_google(
        &mut self,
        sub: &str,
    ) -> impl Future<Output = Result<Option<Login>, RepoError>> + Send;

    fn email_exists(&mut self, email: &str)
    -> impl Future<Output = Result<bool, RepoError>> + Send;

    /// The user's current `token_version`; `None` when the account is gone.
    fn token_version(
        &mut self,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<i32>, RepoError>> + Send;

    /// Sets the role and bumps `token_version`, so old tokens stop working.
    /// Returns the stored email, or `None` when no user has that email.
    fn set_role(
        &mut self,
        email: &str,
        role_id: i32,
    ) -> impl Future<Output = Result<Option<String>, RepoError>> + Send;

    /// Sets the username. `false` when the account is gone.
    fn set_username(
        &mut self,
        id: Uuid,
        username: &str,
    ) -> impl Future<Output = Result<bool, RepoError>> + Send;

    /// Sets the display name. `false` when the account is gone.
    fn set_display_name(
        &mut self,
        id: Uuid,
        name: &str,
    ) -> impl Future<Output = Result<bool, RepoError>> + Send;

    /// `None` when the account is gone, `Some(None)` when it has no password identity.
    fn password_hash(
        &mut self,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<Option<String>>, RepoError>> + Send;

    /// Sets the email and bumps `token_version`, so old tokens stop working.
    /// A taken email is `RepoError::Conflict`. `None` when the account is gone.
    fn set_email(
        &mut self,
        id: Uuid,
        email: &str,
    ) -> impl Future<Output = Result<Option<Login>, RepoError>> + Send;

    /// Sets the password hash and bumps `token_version`. `None` when the account
    /// is gone or has no password identity.
    fn set_password(
        &mut self,
        id: Uuid,
        hash: &str,
    ) -> impl Future<Output = Result<Option<Login>, RepoError>> + Send;

    /// Whether this user is linked to that Google subject.
    fn has_google(
        &mut self,
        id: Uuid,
        sub: &str,
    ) -> impl Future<Output = Result<bool, RepoError>> + Send;

    /// Deletes the user; the FK cascades remove their data and identities.
    fn delete(&mut self, id: Uuid) -> impl Future<Output = Result<(), RepoError>> + Send;
}
