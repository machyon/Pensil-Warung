//! Shim: the paging types moved to `application::ports::paging`, the cursor
//! encoding to `adapters::http::pagination`.

pub use crate::adapters::http::pagination::{decode_day, encode_day};
pub use crate::application::ports::paging::*;
