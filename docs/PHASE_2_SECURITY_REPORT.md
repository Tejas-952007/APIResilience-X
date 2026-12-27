# Phase 2 Security Report — APIResilience-X

## 1. Closure of Phase 1.5 Open Findings

1. **HTTP Streaming & Timeout Security (`crates/arx-probe/tests/http_security.rs`):**
   - Verified against live local `axum` and raw TCP mock servers:
     - Responses within `max_probe_body_bytes` succeed.
     - Oversized `Content-Length` responses fail before reading body (`ArxError::PayloadTooLarge`).
     - Chunked responses without `Content-Length` abort mid-stream (`chunks_sent < 20`) and return `ArxError::PayloadTooLarge`.
     - Slow responses exceeding `http_timeout_ms` return `ArxError::Timeout`.
     - Abrupt mid-stream socket drops return `ArxError::Network`.
     - Subsequent requests on the same `BoundedHttpClient` succeed cleanly.
2. **JSON Maximum-Depth Enforcement (`crates/arx-core/src/json_depth.rs`):**
   - Implemented `parse_json_bounded(bytes, max_depth)` using a non-recursive iterative byte scanner (`check_json_depth`) before `serde_json::from_slice`.
   - Boundary tests verify depth `64` is accepted, while depth `65` and depth `1000` are rejected with `ArxError::PayloadTooLarge` without stack overflow.
   - Enforced in both `arx-probe` (`ApiObserver::observe`) and `arx-drift` (`validate_json_bytes_against_schema`).

## 2. Observer Security Controls Verified

- **SSRF & DNS Rebinding:** `validate_outbound_url` + `SsrfSafeDnsResolver` (`reqwest::dns::Resolve`, 2s DNS timeout) block `169.254.169.254`, private/loopback/benchmark IPs, and non-`https` schemes in production mode.
- **Header Allowlist:** `ApiObserver` strips non-allowlisted headers (verified `set-cookie` is never persisted).
- **Secret Redaction:** `redact_url_query` and `redact_json_secrets` redact credentials, query tokens, and sensitive JSON keys (`api_key`, `token`, `secret`, `password`, etc.) prior to SQLite persistence and audit logging.
- **Tamper-Evident Audit Chain:** Every observation appends a `SHA-256` hash-chained, `fsync`-backed JSONL entry (`0600` permissions), verified via `JsonlAuditSink::verify_chain()`.
