//! In-memory implementations of the ports, for use-case tests. Repos are added
//! as the features move.

use std::sync::{Arc, Mutex};

use time::OffsetDateTime;

use crate::application::ports::clock::Clock;
use crate::application::ports::db::{Database, RepoError, Session};

mod auth;
mod transactions;
mod users;

pub use auth::{FakeGoogle, FakeHasher, FakeTokens};
use transactions::{FakeMovement, FakeProduct, FakeTransaction};
use users::FakeUser;

/// The whole in-memory database.
#[derive(Clone, Default)]
struct Store {
    users: Vec<FakeUser>,
    products: Vec<FakeProduct>,
    movements: Vec<FakeMovement>,
    transactions: Vec<FakeTransaction>,
    last_id: i64,
}

impl Store {
    fn next_id(&mut self) -> i64 {
        self.last_id += 1;
        self.last_id
    }
}

/// `session()` shares the database, so each write is final. `begin()` works on
/// a copy that `commit()` swaps in; dropping the session discards it.
#[derive(Clone, Default)]
pub struct FakeDatabase {
    store: Arc<Mutex<Store>>,
}

pub struct FakeSession {
    store: Arc<Mutex<Store>>,
    /// Where `commit()` puts the copy; `None` for an autocommit session.
    commit_to: Option<Arc<Mutex<Store>>>,
}

impl Database for FakeDatabase {
    type Session = FakeSession;

    async fn session(&self) -> Result<FakeSession, RepoError> {
        Ok(FakeSession {
            store: self.store.clone(),
            commit_to: None,
        })
    }

    async fn begin(&self) -> Result<FakeSession, RepoError> {
        let copy = self.store.lock().unwrap().clone();
        Ok(FakeSession {
            store: Arc::new(Mutex::new(copy)),
            commit_to: Some(self.store.clone()),
        })
    }
}

impl Session for FakeSession {
    async fn commit(self) -> Result<(), RepoError> {
        if let Some(target) = &self.commit_to {
            *target.lock().unwrap() = self.store.lock().unwrap().clone();
        }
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
    use rust_decimal::Decimal;
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;

    #[tokio::test]
    async fn begin_works_on_a_copy_that_commit_swaps_in() {
        let db = FakeDatabase::default();
        let user = Uuid::new_v4();
        let mut tx = db.begin().await.unwrap();
        let product = tx.add_product(user, "Kopi", 5000, 3);
        let mut auto = db.session().await.unwrap();
        assert_eq!(
            auto.stock_of(product),
            None,
            "uncommitted writes are private"
        );
        tx.commit().await.unwrap();
        assert_eq!(auto.stock_of(product), Some(Decimal::from(3)));

        // Dropped without commit: rolled back.
        let mut tx = db.begin().await.unwrap();
        let gone = tx.add_product(user, "Teh", 3000, 1);
        drop(tx);
        assert_eq!(auto.stock_of(gone), None);

        // An autocommit session keeps its writes when dropped.
        let kept = db
            .session()
            .await
            .unwrap()
            .add_product(user, "Gula", 1000, 2);
        assert_eq!(auto.stock_of(kept), Some(Decimal::from(2)));
    }

    #[tokio::test]
    async fn fakes_start_sessions_and_tell_the_time() {
        let db = FakeDatabase::default();
        db.session().await.unwrap();
        db.begin().await.unwrap().commit().await.unwrap();
        let at = datetime!(2026-01-02 03:04:05 UTC);
        assert_eq!(FixedClock(at).now(), at);
    }
}
