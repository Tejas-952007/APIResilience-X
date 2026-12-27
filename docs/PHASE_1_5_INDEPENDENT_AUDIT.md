# Phase 1.5 Independent Engineering & Security Audit — APIResilience-X

**Role:** Independent Principal Rust Engineer & Security Reviewer  
**Audit Date:** 2026-12-26  
**Workspace:** `/home/tejas/APIResilience-X`  
**Scope:** Full source-code, dependency, security, architecture, and test-quality audit of all six Phase 1 crates (`arx-core`, `arx-probe`, `arx-drift`, `arx-adapter`, `arx-store`, `arx-cli`).

---

## 1. Executive Verdict

Phase 1's workspace structure, crate boundaries, `unsafe_code = "forbid"` enforcement, SQLite WAL migrations, and health endpoints are **sound**. However, the independent audit uncovered **1 CRITICAL** SSRF/DNS-rebinding gap and several **HIGH/MEDIUM** validation and persistence defects that were **fixed** during this audit, plus **2 remaining MEDIUM** runtime test-coverage gaps (noted below) that should be addressed early in Phase 2.

---

## 2. Classified Audit Findings

### CRITICAL
- **`[CRITICAL -> FIXED]` Domain-Name SSRF & DNS Rebinding Bypass (`crates/arx-probe/src/lib.rs`):**
  - *Initial Defect:* `validate_outbound_url` only inspected `Host::Ipv4` and `Host::Ipv6` literals. A domain name (e.g., `localhost`, `evil.nip.io`, or a DNS-rebinding domain) bypassed `validate_outbound_url` and was resolved later by `reqwest` at connect time.
  - *Fix Applied:* Implemented `SsrfSafeDnsResolver` (`reqwest::dns::Resolve`) with a `2,000 ms` `tokio::time::timeout`, validating **every** resolved `SocketAddr::ip()` against `is_blocked_ip` before `reqwest` opens a TCP socket (eliminating both DNS SSRF and TOCTOU DNS rebinding). Added `198.18.0.0/15` (benchmarking) and `192.0.0.0/24` (IETF protocol) to `is_blocked_ip`. Added regression tests (`ssrf_blocks_metadata_private_benchmark_and_ipv4_mapped_ips`, `dns_resolver_blocks_localhost_in_production_mode`).

### HIGH
- **`[HIGH -> FIXED]` Incomplete Lossless Coercion Guard (`crates/arx-adapter/src/lib.rs`):**
  - *Initial Defect:* `CoerceChecked` only rejected `Float -> Int`, implicitly allowing other invalid/lossy pairs like `String -> Int` or `Bool -> Int`.
  - *Fix Applied:* Switched to an explicit lossless allowlist (`Int -> Float`, `Int -> String`, `Float -> String`, `Bool -> String`), rejecting all other coercions with `ArxError::AdapterRejected`.

### MEDIUM
- **`[MEDIUM -> FIXED]` Missing RFC 6901 Escape Validation (`crates/arx-adapter/src/lib.rs`):**
  - *Initial Defect:* `validate_json_pointer` accepted invalid tilde escapes (e.g., `/bad~2escape`, trailing `~`) and control characters.
  - *Fix Applied:* Enforced strict RFC 6901 `~0`/`~1` escape checking and rejected ASCII control characters, with unit test coverage.
- **`[MEDIUM -> FIXED]` Audit Log File Permissions & Missing Tamper-Detection Test (`crates/arx-store/src/audit.rs`):**
  - *Initial Defect:* `audit.jsonl` was created with default `umask` instead of `0600` (`INV-6.1`), and no test verified that tampering with a persisted line breaks `verify_chain()`.
  - *Fix Applied:* Added `0600` Unix mode on file creation and added an explicit tamper-detection assertion in `audit_sink_chains_entries_and_redacts_secrets`.
- **`[MEDIUM -> FIXED]` Silent No-Op in `SqliteStore::save_fingerprint` (`crates/arx-store/src/sqlite.rs`):**
  - *Initial Defect:* `save_fingerprint` returned `Ok(())` while discarding data.
  - *Fix Applied:* Changed to return `Err(ArxError::Storage(...))` explicitly until Phase 2 adds the `behaviour_fingerprints` table.
- **`[MEDIUM -> FIXED]` URL Credential Leak in `redact_url_query` (`crates/arx-core/src/redaction.rs`):**
  - *Initial Defect:* `redact_url_query` redacted query parameters but left `user:pass@` intact if present.
  - *Fix Applied:* Redacts `username` and `password` segments when present.
- **`[MEDIUM — OPEN]` `BoundedHttpClient::execute` Runtime Behavior Untested:**
  - *Observation:* While `validate_outbound_url` and `SsrfSafeDnsResolver` are unit-tested, `BoundedHttpClient::execute` (streaming `max_body_bytes` abort, `http_timeout_ms` timeout, `Policy::none()` redirect block, and `rustls` TLS) has **not yet been exercised against a live local mock server** in Phase 1. Must be tested in Phase 2 before probing external targets.
- **`[MEDIUM — OPEN]` JSON Depth Limit (`json_max_depth`) Enforced at Config Only:**
  - *Observation:* `ArxConfig::json_max_depth` (default `64`) is validated in `ArxConfig::validate()`, but `arx-drift::validate_json_against_schema` accepts a pre-parsed `serde_json::Value` (`serde_json`'s default depth limit is `128`). A bounded-depth JSON deserializer wrapper is needed in Phase 2 when ingesting untrusted response bytes.

### LOW
- **`[LOW -> FIXED]` Missing `SIGTERM` Handling (`crates/arx-cli/src/main.rs`):**
  - *Fix Applied:* Added Unix `SIGTERM` listener alongside `ctrl_c()` for clean container/systemd shutdown.
- **`[LOW — OPEN]` `list_field_usages` Fallback on Unknown Enum (`crates/arx-store/src/sqlite.rs`):**
  - *Observation:* `list_field_usages` still falls back via `.unwrap_or(AccessMode::ReadRequired)` if corrupt enum text exists in SQLite. Should return `ArxError::Storage` in Phase 2.

### PASS
- **`[PASS]` Acyclic 6-Crate Architecture & `unsafe_code = "forbid"`:** Verified `arx-probe`, `arx-drift`, `arx-adapter`, and `arx-store` depend only on `arx-core`; `arx-cli` wires all 5 cleanly; zero `unsafe` blocks anywhere.
- **`[PASS]` Redirect Lockdown & `rustls` TLS:** `reqwest` uses `rustls-tls` (`default-features = false`, no `openssl-sys`) and `Policy::none()`.
- **`[PASS]` SQLite Transaction Safety & Idempotent Migrations:** `PRAGMA foreign_keys = ON`, `WAL` mode, and transactional `schema_migrations` tracking verified.
- **`[PASS]` Axum `/healthz`, `/readyz` (200 & 503), and Clean Shutdown:** Verified via real TCP loopback integration tests (`health_and_startup.rs`).

---

## 3. Verification Outputs (Post-Fix)

Executed after all Phase 1.5 fixes:

- `cargo fmt --check`: **exit 0**
- `cargo check --workspace`: **exit 0** (0 warnings)
- `cargo test --workspace`: **exit 0** — **19 passed, 0 failed**:
  - `arx-core`: 8 passed
  - `arx-store`: 3 passed
  - `arx-probe`: 3 passed
  - `arx-adapter`: 2 passed
  - `arx-drift`: 1 passed
  - `arx-cli` integration (`health_and_startup.rs`): 2 passed
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: **exit 0** (0 warnings)

**Stopped after Phase 1.5 Audit.** Ready for Phase 2 authorization when approved.
