//! SQLite WAL persistence, idempotent migrations, and tamper-evident JSONL
//! audit logging for APIResilience-X.

pub mod audit;
pub mod migrations;
pub mod sqlite;

pub use audit::JsonlAuditSink;
pub use sqlite::SqliteStore;
