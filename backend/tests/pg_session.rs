//! `PgSession`: commit persists, drop without commit rolls back.

mod common;

use backend::adapters::pg::PgDatabase;
use backend::application::ports::db::{Database, Session};
use common::TestApp;

async fn count(db: &PgDatabase) -> i64 {
    let s = db.session().await.unwrap();
    s.client()
        .query_one("SELECT count(*) FROM session_probe", &[])
        .await
        .unwrap()
        .get(0)
}

#[tokio::test]
async fn commit_persists_and_drop_rolls_back() {
    // One connection only: a leaked half-open transaction would be reused or hang.
    let app = TestApp::with_config(|c| c.database_pool_max = 1).await;
    app.client()
        .await
        .batch_execute("CREATE TABLE session_probe (id int)")
        .await
        .unwrap();
    let db = PgDatabase::new(app.pool.clone());

    let s = db.begin().await.unwrap();
    s.client()
        .execute("INSERT INTO session_probe VALUES (1)", &[])
        .await
        .unwrap();
    drop(s);
    assert_eq!(count(&db).await, 0, "dropped session must roll back");
    for _ in 0..10 {
        assert_eq!(count(&db).await, 0);
    }

    let s = db.begin().await.unwrap();
    s.client()
        .execute("INSERT INTO session_probe VALUES (2)", &[])
        .await
        .unwrap();
    s.commit().await.unwrap();
    assert_eq!(count(&db).await, 1, "committed row is present");
}
