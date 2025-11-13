use anyhow::Result;
use std::sync::Arc;
use surrealdb_core::kvs::SizedClock;
use surrealdb_core::kvs::{Datastore, LockType, TransactionType};
use surrealdb_foundationdb::FoundationDBComposer;
use uuid::Uuid;

/// Helper function to create a test datastore
async fn create_test_datastore() -> Result<Datastore> {
    let composer = FoundationDBComposer();
    let path = "fdb:"; // Use default cluster file
    let clock = Arc::new(SizedClock::system());
    let id = Uuid::new_v4();

    let ds = Datastore::new_with_clock(&composer, path, Some(clock))
        .await?
        .with_node_id(id);

    // Clear any existing test data
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.delr(b"test_".to_vec()..b"test`".to_vec()).await?; // Range that covers all "test_*" keys
    tx.commit().await?;

    Ok(ds)
}

#[tokio::test]
async fn test_basic_put_get() -> Result<()> {
    let ds = create_test_datastore().await?;

    // Write data
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.put(b"test_key1".to_vec(), b"test_value1".to_vec(), None)
        .await?;
    tx.commit().await?;

    // Read data
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let val = tx.get(b"test_key1".to_vec(), None).await?;
    assert_eq!(val, Some(b"test_value1".to_vec()));
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.del(b"test_key1".to_vec()).await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test]
async fn test_set_operation() -> Result<()> {
    let ds = create_test_datastore().await?;

    // Set (creates or updates)
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.set(b"test_key2".to_vec(), b"value1".to_vec(), None)
        .await?;
    tx.commit().await?;

    // Verify
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let val = tx.get(b"test_key2".to_vec(), None).await?;
    assert_eq!(val, Some(b"value1".to_vec()));
    tx.cancel().await?;

    // Update with set
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.set(b"test_key2".to_vec(), b"value2".to_vec(), None)
        .await?;
    tx.commit().await?;

    // Verify update
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let val = tx.get(b"test_key2".to_vec(), None).await?;
    assert_eq!(val, Some(b"value2".to_vec()));
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.del(b"test_key2".to_vec()).await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test]
async fn test_put_fails_if_exists() -> Result<()> {
    let ds = create_test_datastore().await?;

    // First put succeeds
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.put(b"test_key3".to_vec(), b"value1".to_vec(), None)
        .await?;
    tx.commit().await?;

    // Second put should fail
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    let result = tx
        .put(b"test_key3".to_vec(), b"value2".to_vec(), None)
        .await;
    assert!(result.is_err(), "Put should fail on existing key");
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.del(b"test_key3".to_vec()).await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test]
async fn test_exists() -> Result<()> {
    let ds = create_test_datastore().await?;

    // Check non-existent key
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let exists = tx.exists(b"test_key4".to_vec(), None).await?;
    assert!(!exists);
    tx.cancel().await?;

    // Create key
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.put(b"test_key4".to_vec(), b"value".to_vec(), None)
        .await?;
    tx.commit().await?;

    // Check existing key
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let exists = tx.exists(b"test_key4".to_vec(), None).await?;
    assert!(exists);
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.del(b"test_key4".to_vec()).await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test]
async fn test_delete() -> Result<()> {
    let ds = create_test_datastore().await?;

    // Create key
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.put(b"test_key5".to_vec(), b"value".to_vec(), None)
        .await?;
    tx.commit().await?;

    // Delete key
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.del(b"test_key5".to_vec()).await?;
    tx.commit().await?;

    // Verify deletion
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let val = tx.get(b"test_key5".to_vec(), None).await?;
    assert_eq!(val, None);
    tx.cancel().await?;

    Ok(())
}

#[tokio::test]
async fn test_transaction_rollback() -> Result<()> {
    let ds = create_test_datastore().await?;

    // Start transaction and write
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.put(b"test_key6".to_vec(), b"value".to_vec(), None)
        .await?;
    // Don't commit - cancel instead
    tx.cancel().await?;

    // Verify data was not written
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let val = tx.get(b"test_key6".to_vec(), None).await?;
    assert_eq!(val, None);
    tx.cancel().await?;

    Ok(())
}

#[tokio::test]
async fn test_scan_keys() -> Result<()> {
    let ds = create_test_datastore().await?;

    // Create multiple keys
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    for i in 0..5 {
        let key = format!("test_scan_{}", i);
        let value = format!("value_{}", i);
        tx.put(key.as_bytes().to_vec(), value.as_bytes().to_vec(), None)
            .await?;
    }
    tx.commit().await?;

    // Scan keys
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let keys = tx
        .keys(b"test_scan_".to_vec()..b"test_scan`".to_vec(), 10, None)
        .await?;
    assert_eq!(keys.len(), 5);
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.delr(b"test_scan_".to_vec()..b"test_scan`".to_vec())
        .await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test]
async fn test_scan_key_value_pairs() -> Result<()> {
    let ds = create_test_datastore().await?;

    // Create multiple keys
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    for i in 0..3 {
        let key = format!("test_kv_{}", i);
        let value = format!("value_{}", i);
        tx.put(key.as_bytes().to_vec(), value.as_bytes().to_vec(), None)
            .await?;
    }
    tx.commit().await?;

    // Scan key-value pairs
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let pairs = tx
        .scan(b"test_kv_".to_vec()..b"test_kv`".to_vec(), 10, None)
        .await?;
    assert_eq!(pairs.len(), 3);

    // Verify values
    for (key, value) in &pairs {
        let key_str = String::from_utf8_lossy(key);
        let value_str = String::from_utf8_lossy(value);
        assert!(key_str.starts_with("test_kv_"));
        assert!(value_str.starts_with("value_"));
    }
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.delr(b"test_kv_".to_vec()..b"test_kv`".to_vec()).await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test]
async fn test_range_delete() -> Result<()> {
    let ds = create_test_datastore().await?;

    // Create multiple keys
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    for i in 0..5 {
        let key = format!("test_range_{}", i);
        let value = format!("value_{}", i);
        tx.put(key.as_bytes().to_vec(), value.as_bytes().to_vec(), None)
            .await?;
    }
    tx.commit().await?;

    // Delete range
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.delr(b"test_range_".to_vec()..b"test_range`".to_vec())
        .await?;
    tx.commit().await?;

    // Verify all deleted
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let keys = tx
        .keys(b"test_range_".to_vec()..b"test_range`".to_vec(), 10, None)
        .await?;
    assert_eq!(keys.len(), 0);
    tx.cancel().await?;

    Ok(())
}

#[tokio::test]
async fn test_conditional_put() -> Result<()> {
    let ds = create_test_datastore().await?;

    // putc on non-existent key with None check should succeed
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.putc(b"test_putc".to_vec(), b"value1".to_vec(), None)
        .await?;
    tx.commit().await?;

    // putc with wrong check value should fail
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    let result = tx
        .putc(
            b"test_putc".to_vec(),
            b"value2".to_vec(),
            Some(b"wrong_value".to_vec()),
        )
        .await;
    assert!(result.is_err(), "putc should fail with wrong check value");
    tx.cancel().await?;

    // putc with correct check value should succeed
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.putc(
        b"test_putc".to_vec(),
        b"value2".to_vec(),
        Some(b"value1".to_vec()),
    )
    .await?;
    tx.commit().await?;

    // Verify update
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let val = tx.get(b"test_putc".to_vec(), None).await?;
    assert_eq!(val, Some(b"value2".to_vec()));
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.del(b"test_putc".to_vec()).await?;
    tx.commit().await?;

    Ok(())
}

#[tokio::test]
async fn test_conditional_delete() -> Result<()> {
    let ds = create_test_datastore().await?;

    // Create key
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.put(b"test_delc".to_vec(), b"value".to_vec(), None)
        .await?;
    tx.commit().await?;

    // delc with wrong check value should fail
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    let result = tx
        .delc(b"test_delc".to_vec(), Some(b"wrong_value".to_vec()))
        .await;
    assert!(result.is_err(), "delc should fail with wrong check value");
    tx.cancel().await?;

    // delc with correct check value should succeed
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.delc(b"test_delc".to_vec(), Some(b"value".to_vec()))
        .await?;
    tx.commit().await?;

    // Verify deletion
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    let val = tx.get(b"test_delc".to_vec(), None).await?;
    assert_eq!(val, None);
    tx.cancel().await?;

    Ok(())
}

#[tokio::test]
async fn test_multiple_operations_in_transaction() -> Result<()> {
    let ds = create_test_datastore().await?;

    // Perform multiple operations in one transaction
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.put(b"test_multi_1".to_vec(), b"value1".to_vec(), None)
        .await?;
    tx.put(b"test_multi_2".to_vec(), b"value2".to_vec(), None)
        .await?;
    tx.set(b"test_multi_3".to_vec(), b"value3".to_vec(), None)
        .await?;
    tx.commit().await?;

    // Verify all operations succeeded
    let tx = ds
        .transaction(TransactionType::Read, LockType::Optimistic)
        .await?;
    assert_eq!(
        tx.get(b"test_multi_1".to_vec(), None).await?,
        Some(b"value1".to_vec())
    );
    assert_eq!(
        tx.get(b"test_multi_2".to_vec(), None).await?,
        Some(b"value2".to_vec())
    );
    assert_eq!(
        tx.get(b"test_multi_3".to_vec(), None).await?,
        Some(b"value3".to_vec())
    );
    tx.cancel().await?;

    // Cleanup
    let tx = ds
        .transaction(TransactionType::Write, LockType::Optimistic)
        .await?;
    tx.delr(b"test_multi_".to_vec()..b"test_multi`".to_vec())
        .await?;
    tx.commit().await?;

    Ok(())
}
