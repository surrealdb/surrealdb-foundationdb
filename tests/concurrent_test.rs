use anyhow::Result;
use std::sync::Arc;
use surrealdb_core::kvs::SizedClock;
use surrealdb_core::kvs::{Datastore, LockType, TransactionType};
use surrealdb_foundationdb::FoundationDBComposer;
use tokio::task::JoinSet;
use uuid::Uuid;

/// Helper function to create a test datastore
async fn create_test_datastore() -> Result<Datastore> {
    let composer = FoundationDBComposer();
    let path = "fdb:";
    let clock = Arc::new(SizedClock::system());
    let id = Uuid::new_v4();

    let ds = Datastore::new_with_clock(&composer, path, Some(clock))
        .await?
        .with_node_id(id);

    // Clear any existing test data
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.delr(b"concurrent_".to_vec()..b"concurrent`".to_vec())
        .await?;
    tx.commit().await?;

    Ok(ds)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_concurrent_reads() -> Result<()> {
    let ds = Arc::new(create_test_datastore().await?);

    // Setup: Write some data
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.put(
        b"concurrent_read_key".to_vec(),
        b"shared_value".to_vec(),
        None,
    )
    .await?;
    tx.commit().await?;

    // Spawn multiple concurrent readers
    let mut tasks = JoinSet::new();
    for i in 0..10 {
        let ds_clone = Arc::clone(&ds);
        tasks.spawn(async move {
            let tx = ds_clone
                .transaction(TransactionType::Read, LockType::Optimistic)
                .await?;
            let val = tx.get(b"concurrent_read_key".to_vec(), None).await?;
            tx.cancel().await?;
            assert_eq!(
                val,
                Some(b"shared_value".to_vec()),
                "Reader {} got wrong value",
                i
            );
            Ok::<(), anyhow::Error>(())
        });
    }

    // Wait for all readers to complete
    while let Some(result) = tasks.join_next().await {
        result??;
    }

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.del(b"concurrent_read_key".to_vec()).await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_concurrent_writes_different_keys() -> Result<()> {
    let ds = Arc::new(create_test_datastore().await?);

    // Spawn multiple concurrent writers on different keys
    let mut tasks = JoinSet::new();
    for i in 0..10 {
        let ds_clone = Arc::clone(&ds);
        tasks.spawn(async move {
            let key = format!("concurrent_write_{}", i);
            let value = format!("value_{}", i);

            let tx = ds_clone
                .transaction(TransactionType::Write, LockType::Optimistic)
                .await?;
            tx.put(key.as_bytes().to_vec(), value.as_bytes().to_vec(), None)
                .await?;
            tx.commit().await?;

            Ok::<(), anyhow::Error>(())
        });
    }

    // Wait for all writers to complete
    while let Some(result) = tasks.join_next().await {
        result??;
    }

    // Verify all writes succeeded
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    for i in 0..10 {
        let key = format!("concurrent_write_{}", i);
        let expected_value = format!("value_{}", i);
        let val = tx.get(key.as_bytes().to_vec(), None).await?;
        assert_eq!(val, Some(expected_value.as_bytes().to_vec()));
    }
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.delr(b"concurrent_write_".to_vec()..b"concurrent_write`".to_vec())
        .await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_concurrent_updates_same_key() -> Result<()> {
    let ds = Arc::new(create_test_datastore().await?);

    // Setup: Create initial key
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.put(b"concurrent_update_key".to_vec(), b"0".to_vec(), None)
        .await?;
    tx.commit().await?;

    // Spawn multiple concurrent updaters on the same key
    // Some will succeed, some may conflict and retry
    let mut tasks = JoinSet::new();
    for i in 0..5 {
        let ds_clone = Arc::clone(&ds);
        tasks.spawn(async move {
            let value = format!("update_{}", i);

            // Retry logic for conflicts
            for _attempt in 0..3 {
                let tx = ds_clone
                    .transaction(TransactionType::Write, LockType::Optimistic)
                    .await?;
                match tx
                    .set(
                        b"concurrent_update_key".to_vec(),
                        value.as_bytes().to_vec(),
                        None,
                    )
                    .await
                {
                    Ok(_) => {
                        tx.commit().await?;
                        return Ok::<(), anyhow::Error>(());
                    }
                    Err(e) => {
                        tx.cancel().await?;
                        // If it's a conflict, retry, otherwise fail
                        if !e.to_string().contains("conflict") {
                            return Err(e);
                        }
                        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
                    }
                }
            }

            Ok::<(), anyhow::Error>(())
        });
    }

    // Wait for all updaters to complete
    while let Some(result) = tasks.join_next().await {
        result??;
    }

    // Verify some value was written (we don't know which one won)
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let val = tx.get(b"concurrent_update_key".to_vec(), None).await?;
    assert!(
        val.is_some(),
        "Key should have a value after concurrent updates"
    );
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.del(b"concurrent_update_key".to_vec()).await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_transaction_isolation() -> Result<()> {
    let ds = Arc::new(create_test_datastore().await?);

    // Setup: Write initial value
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.put(b"concurrent_isolation".to_vec(), b"initial".to_vec(), None)
        .await?;
    tx.commit().await?;

    // Start a long-running read transaction
    let ds_read = Arc::clone(&ds);
    let read_handle = tokio::spawn(async move {
        let tx = ds_read
            .transaction(TransactionType::Read, LockType::Optimistic)
            .await?;
        let val1 = tx.get(b"concurrent_isolation".to_vec(), None).await?;

        // Sleep to allow concurrent write
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

        // Read again in same transaction - should see same value (snapshot isolation)
        let val2 = tx.get(b"concurrent_isolation".to_vec(), None).await?;
        tx.cancel().await?;

        assert_eq!(val1, val2, "Values should be the same within a transaction");
        Ok::<Vec<u8>, anyhow::Error>(val1.unwrap())
    });

    // Give read transaction time to start
    tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;

    // Write a new value while read transaction is active
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.set(b"concurrent_isolation".to_vec(), b"updated".to_vec(), None)
        .await?;
    tx.commit().await?;

    // Wait for read transaction to complete
    let read_value = read_handle.await??;

    // The read transaction should have seen the initial value due to snapshot isolation
    assert_eq!(read_value, b"initial".to_vec());

    // A new read should see the updated value
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let val = tx.get(b"concurrent_isolation".to_vec(), None).await?;
    assert_eq!(val, Some(b"updated".to_vec()));
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.del(b"concurrent_isolation".to_vec()).await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_concurrent_range_operations() -> Result<()> {
    let ds = Arc::new(create_test_datastore().await?);

    // Setup: Create multiple keys
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    for i in 0..20 {
        let key = format!("concurrent_range_{:02}", i);
        let value = format!("value_{}", i);
        tx.put(key.as_bytes().to_vec(), value.as_bytes().to_vec(), None)
            .await?;
    }
    tx.commit().await?;

    // Spawn concurrent range scans
    let mut tasks = JoinSet::new();
    for _ in 0..5 {
        let ds_clone = Arc::clone(&ds);
        tasks.spawn(async move {
            let tx = ds_clone
                .transaction(TransactionType::Read, LockType::Optimistic)
                .await?;
            let keys = tx
                .keys(
                    b"concurrent_range_".to_vec()..b"concurrent_range`".to_vec(),
                    100,
                    None,
                )
                .await?;
            tx.cancel().await?;

            assert_eq!(keys.len(), 20, "Should find all 20 keys");
            Ok::<(), anyhow::Error>(())
        });
    }

    // Wait for all scans to complete
    while let Some(result) = tasks.join_next().await {
        result??;
    }

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.delr(b"concurrent_range_".to_vec()..b"concurrent_range`".to_vec())
        .await?;
    tx.commit().await?;

    Ok(())
}
