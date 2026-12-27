//! Common error taxonomy for APIResilience-X.

use thiserror::Error;

/// Result alias using [`ArxError`].
pub type ArxResult<T> = Result<T, ArxError>;

/// Unified error type shared across all APIResilience-X crates.
#[derive(Debug, Error)]
pub enum ArxError {
    /// Invalid configuration or CLI/environment parameter.
    #[error("configuration error: {0}")]
    Config(String),

    /// Input or schema validation failed.
    #[error("validation error: {0}")]
    Validation(String),

    /// Outbound HTTP or TLS transport failure.
    #[error("network error: {0}")]
    Network(String),

    /// Operation exceeded configured timeout budget.
    #[error("timeout error: {0}")]
    Timeout(String),

    /// Payload exceeded configured byte or depth ceiling.
    #[error("payload limit exceeded: {0}")]
    PayloadTooLarge(String),

    /// Outbound target blocked by SSRF / scheme policy.
    #[error("ssrf policy blocked target: {0}")]
    SsrfBlocked(String),

    /// SQLite or filesystem persistence error.
    #[error("storage error: {0}")]
    Storage(String),

    /// Database schema migration failure.
    #[error("migration error: {0}")]
    Migration(String),

    /// Audit log append or hash-chain verification failure.
    #[error("audit error: {0}")]
    Audit(String),

    /// Adapter AST rejected by safety or validation rules.
    #[error("adapter rejected: {0}")]
    AdapterRejected(String),

    /// Requested entity was not found.
    #[error("not found: {0}")]
    NotFound(String),

    /// Unexpected internal error.
    #[error("internal error: {0}")]
    Internal(String),
}
