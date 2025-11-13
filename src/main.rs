use std::process::ExitCode;
use surrealdb_foundationdb::FoundationDBComposer;
use surrealdb_server::init;

fn main() -> ExitCode {
    // Use the FoundationDB composer
    init(FoundationDBComposer())
}
