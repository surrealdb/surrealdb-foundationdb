//! Error handling implementations for FoundationDB-specific errors.
//!
//! This module provides trait implementations to convert FoundationDB errors
//! into SurrealDB's core error types, with special handling for retryable
//! transaction errors which are critical for FoundationDB's transaction model.

use surrealdb_core::err::Error;

/// Convert FoundationDB errors into SurrealDB errors.
///
/// This implementation checks if the error is retryable and maps it to
/// `Error::TxRetryable` which allows the transaction retry logic to work correctly.
impl From<foundationdb::FdbError> for Error {
    fn from(e: foundationdb::FdbError) -> Error {
        let s = e.to_string();
        if e.is_retryable() {
            return Error::TxRetryable(s);
        }
        if e.is_retryable_not_committed() {
            return Error::TxRetryable(s);
        }
        Error::Ds(s)
    }
}

/// Convert FoundationDB transaction commit errors into SurrealDB errors.
///
/// Similar to `FdbError`, this implementation checks for retryable conditions
/// and maps them appropriately to ensure proper transaction retry behavior.
impl From<foundationdb::TransactionCommitError> for Error {
    fn from(e: foundationdb::TransactionCommitError) -> Error {
        let s = e.to_string();
        if e.is_retryable() {
            return Error::TxRetryable(s);
        }
        if e.is_retryable_not_committed() {
            return Error::TxRetryable(s);
        }
        Error::Tx(s)
    }
}
