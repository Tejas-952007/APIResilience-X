# Phase 2.6 Security Findings Closure — APIResilience-X

**Date:** 2026-12-26  
**Workspace:** `/home/tejas/APIResilience-X`  
**Status:** All 3 Phase 2.5 Open Findings Closed & Verified

---

## 1. Closed Findings

### Finding 1 (`MEDIUM`): Transport Error Information Leakage
- **Original Finding:** `ApiObserver::observe` persisted raw `err.to_string()` into `ApiObservation.error_message`, which for `reqwest` errors can include the full URL with credentials or sensitive query parameters (`?token=...`).
- **Root Cause:** No error-message sanitization step before persisting `ApiObservation`.
- **Exact Code Changes:**
  - Added `sanitize_error_message(raw: &str) -> String` in `crates/arx-core/src/redaction.rs` to redact all embedded `http://`/`https://` URLs via `redact_url_query` (stripping `user:pass@` and sensitive query keys) and redact inline `Bearer <token>` strings.
  - Updated `crates/arx-probe/src/observer.rs` to pass all `error_message` values through `sanitize_error_message` before persistence. Verified `AuditSink` entries only record `error_class`, `outcome`, `status_code`, and `latency_ms` (never `error_message`).
- **Regression Tests:**
  - `arx_core::redaction::tests::sanitize_error_message_redacts_embedded_urls_and_bearer_tokens`
  - `arx_probe::observer::tests::transport_error_message_is_sanitized_before_persistence`

### Finding 2 (`LOW`): IPv6 Special-Purpose Address Coverage
- **Original Finding:** `is_blocked_ip` did not explicitly cover IPv6 NAT64 (`64:ff9b::/96`, `64:ff9b:1::/48`), Discard-Only (`100::/64`), or Documentation (`2001:db8::/32`).
- **Root Cause:** Initial IPv6 check only covered loopback, unspecified, multicast, ULA, link-local, and IPv4-mapped ranges.
- **Exact Code Changes:**
  - Updated `is_blocked_ip` in `crates/arx-probe/src/lib.rs` to block `64:ff9b::/96`, `64:ff9b:1::/48`, `100::/64`, and `2001:db8::/32` while preserving public global unicast IPv6 addresses.
- **Regression Tests:**
  - `arx_probe::tests::ipv6_special_purpose_and_global_unicast_classification` (verifies both blocked special-purpose IPv6s and allowed global unicast IPv6s `2606:4700:4700::1111` / `2001:4860:4860::8888`).

### Finding 3 (`LOW`): Silent `AccessMode` / `EvidenceSource` Default in `SqliteStore::list_field_usages`
- **Original Finding:** `SqliteStore::list_field_usages` used `.unwrap_or(AccessMode::ReadRequired)` and `.unwrap_or(EvidenceSource::ContractManifest)` on `serde_json::from_str`, silently masking corrupt DB rows.
- **Root Cause:** Permissive fallback inside `rusqlite` row mapper.
- **Exact Code Changes:**
  - Updated `SqliteStore::list_field_usages` in `crates/arx-store/src/sqlite.rs` to propagate `serde_json::from_str` failures as `ArxError::Storage(...)`.
- **Regression Tests:**
  - `arx_store::sqlite::tests::corrupt_field_usage_enum_returns_explicit_storage_error`

---

## 2. Regression Verification Output

Executed after the final edit on `2026-12-26`:
- `cargo fmt --check`: **exit 0**
- `cargo check --workspace`: **exit 0**
- `cargo test --workspace`: **exit 0** — **30 passed, 0 failed** (`arx-core`: 12, `arx-store`: 5, `arx-probe`: 5 unit + 1 HTTP security integration, `arx-drift`: 1, `arx-adapter`: 2, `arx-cli`: 4 integration)
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: **exit 0** (0 warnings)

## 3. Remaining Limitations

- Phase 3 capabilities (behavioural fingerprinting, multi-dimensional drift detection, semantic compatibility engine, impact graph scoring, and adapter execution) remain intentionally deferred pending Phase 3 authorization.
