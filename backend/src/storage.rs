//! Shim: `Storage` lives in `application::ports::storage`, the implementations
//! in `infrastructure::storage`.

pub use crate::application::ports::storage::*;
pub use crate::infrastructure::storage::*;
