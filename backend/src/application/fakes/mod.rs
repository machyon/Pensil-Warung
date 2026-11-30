//! In-memory implementations of the ports, for use-case tests. Repos are added
//! as the features move.

use std::sync::{Arc, Mutex};

use time::OffsetDateTime;

use crate::application::ports::clock::Clock;
use crate::application::ports::db::{Database, RepoError, Session};

mod auth;
mod users;

pub use auth::{FakeGoogle, FakeHasher, FakeTokens};
use users::FakeUser;

/// Sessions share one in-memory store; there is no real transaction, so a
/// session dropped without `commit()` keeps its writes.
#[derive(Clone, Default)]
pub struct FakeDatabase {
    users: Arc<Mutex<Vec<FakeUser>>>,
}

pub struct FakeSession {
    users: Arc<Mutex<Vec<FakeUser>>>,
}

impl Database for FakeDatabase {
    type Session = FakeSession;

    async fn session(&self) -> Result<FakeSession, RepoError> {
        Ok(FakeSession {
            users: self.users.clone(),
        })
    }

    async fn begin(&self) -> Result<FakeSession, RepoError> {
        self.session().await
    }
}

impl Session for FakeSession {
    async fn commit(self) -> Result<(), RepoError> {
        Ok(())
    }
}

pub struct FixedClock(pub OffsetDateTime);

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[tokio::test]
    async fn fakes_start_sessions_and_tell_the_time() {
        let db = FakeDatabase::default();
        db.session().await.unwrap();
        db.begin().await.unwrap().commit().await.unwrap();
        let at = datetime!(2026-01-02 03:04:05 UTC);
        assert_eq!(FixedClock(at).now(), at);
    }
}
