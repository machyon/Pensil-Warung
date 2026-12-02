//! Object storage port for product photos. The trait uses boxed futures so it
//! can live behind `Arc<dyn Storage>`.

use std::error::Error;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

pub type StorageError = Box<dyn Error + Send + Sync>;
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, StorageError>> + Send + 'a>>;

pub trait Storage: Send + Sync {
    fn put<'a>(&'a self, key: &'a str, bytes: Vec<u8>, content_type: &'a str) -> BoxFuture<'a, ()>;
    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, ()>;
    /// A signed GET URL. Signing is local, so there is no network call.
    fn presign_get<'a>(&'a self, key: &'a str, ttl: Duration) -> BoxFuture<'a, String>;
}
