use anyhow::Result;
use std::fmt::{Display, Formatter};
use std::sync::Arc;
use surrealdb_core::kvs::{
    SizedClock, TransactionBuilder, TransactionBuilderFactory,
    TransactionBuilderFactoryRequirements, TransactionBuilderRequirements,
};
use surrealdb_core::CommunityComposer;
use tracing::info;

const TARGET: &str = "surrealdb::foundationdb::composer";

/// FoundationDB composer that adds FDB support to SurrealDB
#[derive(Default, Clone)]
pub struct FoundationDBComposer();

impl TransactionBuilderFactoryRequirements for FoundationDBComposer {}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl TransactionBuilderFactory for FoundationDBComposer {
    /// Create a new transaction builder for the given storage path.
    /// Routes to FoundationDBTransactionBuilder for "fdb:" paths,
    /// otherwise delegates to CommunityComposer.
    async fn new_transaction_builder(
        &self,
        path: &str,
        clock: Option<Arc<SizedClock>>,
    ) -> Result<(Box<dyn TransactionBuilder>, Arc<SizedClock>)> {
        match path {
            v if v.starts_with("fdb:") => {
                info!(target: TARGET, "Starting FoundationDB kvs store at {}", path);
                let path = &v[4..]; // Remove "fdb:" prefix
                let v = crate::kvs::fdb::Datastore::new(path).await?;
                let c = clock.unwrap_or_else(|| Arc::new(SizedClock::system()));
                info!(target: TARGET, "Started FoundationDB kvs store");
                Ok((Box::new(FoundationDBTransactionBuilder { datastore: v }), c))
            }
            _ => {
                // Delegate to community datastores
                CommunityComposer()
                    .new_transaction_builder(path, clock)
                    .await
            }
        }
    }

    /// Validate a storage path string.
    /// Accepts "fdb:" paths for FoundationDB, otherwise delegates to CommunityComposer validation.
    fn path_valid(path: &str) -> Result<String> {
        match path {
            v if v.starts_with("fdb:") => Ok(path.to_string()),
            _ => CommunityComposer::path_valid(path),
        }
    }
}

/// FoundationDB transaction builder
pub struct FoundationDBTransactionBuilder {
    datastore: crate::kvs::fdb::Datastore,
}

impl TransactionBuilderRequirements for FoundationDBTransactionBuilder {}

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl TransactionBuilder for FoundationDBTransactionBuilder {
    async fn new_transaction(
        &self,
        write: bool,
        lock: bool,
    ) -> Result<(Box<dyn surrealdb_core::kvs::api::Transaction>, bool)> {
        Ok((self.datastore.transaction(write, lock).await?, true))
    }

    async fn shutdown(&self) -> Result<()> {
        self.datastore.shutdown().await
    }
}

impl Display for FoundationDBTransactionBuilder {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "FoundationDB")
    }
}
