//! Pensil Warung API as a library, so the binary in `main.rs` and the
//! integration tests in `tests/` share the same modules.

pub mod account;
pub mod adapters;
pub mod analytics;
pub mod application;
pub mod auth;
pub mod broadcasts;
pub mod catat;
pub mod common;
pub mod config;
pub mod db;
pub mod domain;
pub mod error;
pub mod infrastructure;
pub mod products;
pub mod routes;
pub mod state;
pub mod storage;
pub mod transactions;
