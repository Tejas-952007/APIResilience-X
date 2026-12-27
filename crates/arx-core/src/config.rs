//! Configuration management for APIResilience-X.
//!
//! All network, payload, and parser limits default to fail-closed bounds
//! specified in Phase 0 (`SECURITY_AGENT_REPORT.md`).

use std::net::SocketAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{ArxError, ArxResult};

/// Structured log output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LogFormat {
    /// Human-readable compact logs.
    #[default]
    Pretty,
    /// Machine-parseable JSON lines.
    Json,
}

/// Authoritative runtime configuration for APIResilience-X.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArxConfig {
    /// Socket address for the Axum HTTP server (`127.0.0.1:8080` default).
    pub listen_addr: SocketAddr,
    /// Path to the SQLite database file (or `:memory:` for ephemeral tests).
    pub db_path: PathBuf,
    /// Directory for append-only hash-chained JSONL audit logs.
    pub audit_dir: PathBuf,
    /// Total outbound HTTP request timeout in milliseconds (default: 15,000 ms).
    pub http_timeout_ms: u64,
    /// Maximum response body size for drift probes in bytes (default: 4 MiB).
    pub max_probe_body_bytes: usize,
    /// Maximum response body size for proxied payloads in bytes (default: 16 MiB).
    pub max_proxy_body_bytes: usize,
    /// Maximum JSON nesting depth permitted during parsing (default: 64).
    pub json_max_depth: usize,
    /// Allow `http://` targets on localhost for offline testing only.
    pub allow_insecure_http_local: bool,
    /// Structured log format.
    pub log_format: LogFormat,
}

impl Default for ArxConfig {
    fn default() -> Self {
        Self {
            listen_addr: "127.0.0.1:8080"
                .parse()
                .expect("static loopback socket addr must parse"),
            db_path: PathBuf::from("data/arx.db"),
            audit_dir: PathBuf::from("audit"),
            http_timeout_ms: 15_000,
            max_probe_body_bytes: 4 * 1024 * 1024,
            max_proxy_body_bytes: 16 * 1024 * 1024,
            json_max_depth: 64,
            allow_insecure_http_local: false,
            log_format: LogFormat::Pretty,
        }
    }
}

impl ArxConfig {
    /// Validate configuration invariants before startup.
    pub fn validate(&self) -> ArxResult<()> {
        if self.http_timeout_ms == 0 || self.http_timeout_ms > 120_000 {
            return Err(ArxError::Config(format!(
                "http_timeout_ms must be in 1..=120000, got {}",
                self.http_timeout_ms
            )));
        }
        if self.max_probe_body_bytes == 0 || self.max_probe_body_bytes > 16 * 1024 * 1024 {
            return Err(ArxError::Config(format!(
                "max_probe_body_bytes must be in 1..=16MiB, got {}",
                self.max_probe_body_bytes
            )));
        }
        if self.max_proxy_body_bytes < self.max_probe_body_bytes
            || self.max_proxy_body_bytes > 64 * 1024 * 1024
        {
            return Err(ArxError::Config(format!(
                "max_proxy_body_bytes must be in max_probe_body_bytes..=64MiB, got {}",
                self.max_proxy_body_bytes
            )));
        }
        if self.json_max_depth == 0 || self.json_max_depth > 128 {
            return Err(ArxError::Config(format!(
                "json_max_depth must be in 1..=128, got {}",
                self.json_max_depth
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let cfg = ArxConfig::default();
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn zero_timeout_is_rejected() {
        let cfg = ArxConfig {
            http_timeout_ms: 0,
            ..ArxConfig::default()
        };
        assert!(matches!(cfg.validate(), Err(ArxError::Config(_))));
    }

    #[test]
    fn excessive_json_depth_is_rejected() {
        let cfg = ArxConfig {
            json_max_depth: 256,
            ..ArxConfig::default()
        };
        assert!(matches!(cfg.validate(), Err(ArxError::Config(_))));
    }
}
