//! In-memory users, with the unique email and username constraints of the table.

use uuid::Uuid;

use super::FakeSession;
use crate::application::ports::db::{Conflict, RepoError};
use crate::application::ports::users::UserRepo;
use crate::domain::users::{Login, NewIdentity, NewUser, ROLE_BROADCASTER, User};

#[derive(Clone)]
pub(super) struct FakeUser {
    id: Uuid,
    email: String,
    username: String,
    display_name: String,
    role_id: i32,
    token_version: i32,
    password_hash: Option<String>,
    google_sub: Option<String>,
}

impl FakeUser {
    fn login(&self) -> Login {
        Login {
            id: self.id,
            role_id: self.role_id,
            token_version: self.token_version,
        }
    }
}

impl UserRepo for FakeSession {
    async fn create(&mut self, user: &NewUser, identity: &NewIdentity) -> Result<Login, RepoError> {
        let mut store = self.store.lock().unwrap();
        let users = &mut store.users;
        let username = format!("user{}", users.len() + 1);
        if users.iter().any(|u| u.email == user.email) {
            return Err(RepoError::Conflict(Conflict::Email));
        }
        if users.iter().any(|u| u.username == username) {
            return Err(RepoError::Conflict(Conflict::Username));
        }
        let (password_hash, google_sub) = match identity {
            NewIdentity::Password { hash } => (Some(hash.clone()), None),
            NewIdentity::Google { sub } => (None, Some(sub.clone())),
        };
        let created = FakeUser {
            id: Uuid::new_v4(),
            email: user.email.clone(),
            display_name: user.display_name.clone().unwrap_or(username.clone()),
            username,
            role_id: 1,
            token_version: 0,
            password_hash,
            google_sub,
        };
        let login = created.login();
        users.push(created);
        Ok(login)
    }

    async fn get(&mut self, id: Uuid) -> Result<Option<User>, RepoError> {
        let store = self.store.lock().unwrap();
        let users = &store.users;
        Ok(users.iter().find(|u| u.id == id).map(|u| User {
            id,
            display_name: u.display_name.clone(),
            username: u.username.clone(),
            email: u.email.clone(),
            role_id: u.role_id,
            role: if u.role_id == ROLE_BROADCASTER {
                "broadcaster"
            } else {
                "user"
            }
            .to_owned(),
            has_password: u.password_hash.is_some(),
        }))
    }

    async fn find_by_email(
        &mut self,
        email: &str,
    ) -> Result<Option<(Login, Option<String>)>, RepoError> {
        let store = self.store.lock().unwrap();
        let users = &store.users;
        let found = users.iter().find(|u| u.email == email);
        Ok(found.map(|u| (u.login(), u.password_hash.clone())))
    }

    async fn find_by_google(&mut self, sub: &str) -> Result<Option<Login>, RepoError> {
        let store = self.store.lock().unwrap();
        let users = &store.users;
        let found = users.iter().find(|u| u.google_sub.as_deref() == Some(sub));
        Ok(found.map(FakeUser::login))
    }

    async fn email_exists(&mut self, email: &str) -> Result<bool, RepoError> {
        Ok(self
            .store
            .lock()
            .unwrap()
            .users
            .iter()
            .any(|u| u.email == email))
    }

    async fn token_version(&mut self, id: Uuid) -> Result<Option<i32>, RepoError> {
        let store = self.store.lock().unwrap();
        let users = &store.users;
        Ok(users.iter().find(|u| u.id == id).map(|u| u.token_version))
    }

    async fn set_role(&mut self, email: &str, role_id: i32) -> Result<Option<String>, RepoError> {
        let mut store = self.store.lock().unwrap();
        let users = &mut store.users;
        let found = users.iter_mut().find(|u| u.email == email.to_lowercase());
        Ok(found.map(|u| {
            u.role_id = role_id;
            u.token_version += 1;
            u.email.clone()
        }))
    }

    async fn set_username(&mut self, id: Uuid, username: &str) -> Result<bool, RepoError> {
        let mut store = self.store.lock().unwrap();
        let users = &mut store.users;
        if users.iter().any(|u| u.id != id && u.username == username) {
            return Err(RepoError::Conflict(Conflict::Username));
        }
        Ok(users
            .iter_mut()
            .find(|u| u.id == id)
            .map(|u| u.username = username.to_owned())
            .is_some())
    }

    async fn set_display_name(&mut self, id: Uuid, name: &str) -> Result<bool, RepoError> {
        let mut store = self.store.lock().unwrap();
        let users = &mut store.users;
        Ok(users
            .iter_mut()
            .find(|u| u.id == id)
            .map(|u| u.display_name = name.to_owned())
            .is_some())
    }

    async fn password_hash(&mut self, id: Uuid) -> Result<Option<Option<String>>, RepoError> {
        let store = self.store.lock().unwrap();
        let users = &store.users;
        Ok(users
            .iter()
            .find(|u| u.id == id)
            .map(|u| u.password_hash.clone()))
    }

    async fn set_email(&mut self, id: Uuid, email: &str) -> Result<Option<Login>, RepoError> {
        let mut store = self.store.lock().unwrap();
        let users = &mut store.users;
        if users.iter().any(|u| u.id != id && u.email == email) {
            return Err(RepoError::Conflict(Conflict::Email));
        }
        Ok(users.iter_mut().find(|u| u.id == id).map(|u| {
            u.email = email.to_owned();
            u.token_version += 1;
            u.login()
        }))
    }

    async fn set_password(&mut self, id: Uuid, hash: &str) -> Result<Option<Login>, RepoError> {
        let mut store = self.store.lock().unwrap();
        let users = &mut store.users;
        let found = users
            .iter_mut()
            .find(|u| u.id == id && u.password_hash.is_some());
        Ok(found.map(|u| {
            u.password_hash = Some(hash.to_owned());
            u.token_version += 1;
            u.login()
        }))
    }

    async fn has_google(&mut self, id: Uuid, sub: &str) -> Result<bool, RepoError> {
        let store = self.store.lock().unwrap();
        let users = &store.users;
        Ok(users
            .iter()
            .any(|u| u.id == id && u.google_sub.as_deref() == Some(sub)))
    }

    async fn delete(&mut self, id: Uuid) -> Result<(), RepoError> {
        self.store.lock().unwrap().users.retain(|u| u.id != id);
        Ok(())
    }
}
