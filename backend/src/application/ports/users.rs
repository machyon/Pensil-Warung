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
}
