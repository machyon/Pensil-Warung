//! Photo processing port: whatever the client sent in, a small JPEG out.

use std::future::Future;

use thiserror::Error;

/// Content type of what `prepare` returns.
pub const CONTENT_TYPE: &str = "image/jpeg";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PhotoError {
    /// Not a decodable jpeg/png/webp, or too large once decoded.
    #[error("unsupported image")]
    Unsupported,
    #[error("could not process image")]
    Failed,
}

pub trait PhotoProcessor: Send + Sync {
    /// Checks the format, shrinks the image to at most 512 px on its longest
    /// side and returns JPEG bytes. Heavy on the CPU, so implementations keep it
    /// off the async threads.
    fn prepare(&self, bytes: Vec<u8>) -> impl Future<Output = Result<Vec<u8>, PhotoError>> + Send;
}
