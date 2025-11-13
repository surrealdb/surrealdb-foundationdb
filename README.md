# SurrealDB FoundationDB storage engine

<p align="center">
    <a href="https://github.com/surrealdb/surrealdb-foundationdb"><img src="https://img.shields.io/badge/version-stable-ff00a0.svg?style=flat-square"></a>
    &nbsp;
    <a href="https://github.com/surrealdb/surrealdb"><img src="https://img.shields.io/badge/built_with-Rust-dca282.svg?style=flat-square"></a>
    &nbsp;
	<a href="https://github.com/surrealdb/surrealdb/actions"><img src="https://img.shields.io/github/actions/workflow/status/surrealdb/surrealdb-foundationdb/ci.yml?style=flat-square&branch=main"></a>
    &nbsp;
    <a href="https://github.com/surrealdb/license"><img src="https://img.shields.io/badge/license-BSL_1.1-00bfff.svg?style=flat-square"></a>
</p>

<p align="center">
	<a href="https://surrealdb.com/discord"><img src="https://img.shields.io/discord/902568124350599239?label=discord&style=flat-square&color=5a66f6" alt="Discord"></a>
	&nbsp;
    <a href="https://x.com/surrealdb"><img src="https://img.shields.io/badge/x-follow_us-222222.svg?style=flat-square" alt="X"></a>
    &nbsp;
    <a href="https://dev.to/surrealdb"><img src="https://img.shields.io/badge/dev-join_us-86f7b7.svg?style=flat-square" alt="Dev"></a>
    &nbsp;
    <a href="https://www.linkedin.com/company/surrealdb/"><img src="https://img.shields.io/badge/linkedin-connect_with_us-0a66c2.svg?style=flat-square" alt="LinkedIn"></a>
	&nbsp;
    <a href="https://www.youtube.com/@surrealdb"><img src="https://img.shields.io/badge/youtube-subscribe-fc1c1c.svg?style=flat-square" alt="YouTube"></a>
</p>

<br>

The FoundationDB backend for SurrealDB, allowing SurrealDB to use FoundationDB as its storage engine.

## Overview

This repository provides a standalone FoundationDB backend for SurrealDB using the composable datastore pattern. It has been extracted from the main SurrealDB codebase to allow independent development and deployment.

## Features

- Full FoundationDB integration for SurrealDB
- Composable architecture - works alongside community datastores
- Optimized transaction handling with configurable timeouts and retry policies
- Support for all SurrealDB features including:
  - ACID transactions
  - Multi-version concurrency control
  - Range queries
  - Atomic operations

## Requirements

- Rust 1.80 or later
- FoundationDB 7.4 client library installed
- A running FoundationDB cluster
- Install FoundationDB using the [official installation guide](https://apple.github.io/foundationdb/getting-started-linux.html).

## Building

```bash
cargo build --release
```

The binary will be available at `target/release/surreal-fdb`.

## Usage

### Starting the Server

Start SurrealDB with FoundationDB backend:

```bash
surreal-fdb start --path fdb:/etc/foundationdb/fdb.cluster
```

Or use the default cluster file location:

```bash
surreal-fdb start --path fdb:
```

### Configuration

FoundationDB-specific settings can be configured via environment variables:

- `SURREAL_FOUNDATIONDB_TRANSACTION_TIMEOUT`: Transaction timeout in milliseconds (default: 5000)
- `SURREAL_FOUNDATIONDB_TRANSACTION_RETRY_LIMIT`: Maximum transaction retry attempts (default: 5)
- `SURREAL_FOUNDATIONDB_TRANSACTION_MAX_RETRY_DELAY`: Maximum delay between retries in milliseconds (default: 500)

Example:

```bash
export SURREAL_FOUNDATIONDB_TRANSACTION_TIMEOUT=10000
surreal-fdb start --path fdb:/etc/foundationdb/fdb.cluster
```

### Full Server Example

```bash
surreal-fdb start \
  --path fdb:/etc/foundationdb/fdb.cluster \
  --bind 0.0.0.0:8000 \
  --user root \
  --pass root \
  --log trace
```

## Development

### Running Tests

Tests require a running FoundationDB cluster. Make sure FoundationDB is installed and running on your system.

**Run all tests:**
```bash
cargo test
```

**Run only unit tests:**
```bash
cargo test --lib
```

**Run only integration tests:**
```bash
cargo test --test '*'
```

**Test Requirements:**
- FoundationDB 7.3+ must be running
- Default cluster file at `/etc/foundationdb/fdb.cluster` or set `FDB_CLUSTER_FILE` environment variable
- Tests use the `test_*` key prefix and clean up after themselves

## Architecture

This crate implements the SurrealDB `TransactionBuilderFactory` trait, allowing it to be composed with other datastores. The key components are:

- `FoundationDBComposer`: Implements the factory pattern for creating FoundationDB transaction builders
- `FoundationDBTransactionBuilder`: Creates and manages FoundationDB transactions
- `Datastore`: FoundationDB-specific datastore implementation
- `Transaction`: FoundationDB transaction implementation adhering to SurrealDB's transaction API

## Contributing

Contributions are welcome! Please read the [CONTRIBUTING.md](CONTRIBUTING.md) file for guidelines.

## License

Licensed under the Apache License, Version 2.0. See LICENSE file for details.