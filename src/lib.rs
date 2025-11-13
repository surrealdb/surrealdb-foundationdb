//! FoundationDB backend for SurrealDB
//!
//! This crate provides a composable FoundationDB backend for SurrealDB,
//! allowing SurrealDB to use FoundationDB as its storage engine.
//!
//! # Usage
//!
//! Run the server with FoundationDB backend:
//!
//! ```bash
//! surreal-fdb start --path fdb:/etc/foundationdb/fdb.cluster
//! ```

mod composer;
mod error;
mod kvs;

pub use composer::FoundationDBComposer;

