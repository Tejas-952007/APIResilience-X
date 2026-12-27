# APIResilience-X — Phase 5.8 Remediation Plan
## Multi-Process Run ID Uniqueness & Idempotent Audit Outbox Reliability

**Scope:** Phase 5.8 only. Preserves all Phase 1–5 security and correctness guarantees, preserves V1–V7 migrations verbatim, and does not begin Phase 6.

---

## 1. Multi-Process Run ID Uniqueness (`crates/arx-drift/src/impact.rs`)
- **Defect:** `IMPACT_RUN_SEQ` (`AtomicU64`) resets to `1` in each OS process, allowing different CLI processes in the same millisecond to generate identical `imp-<endpoint>-<now_ms>-0001` IDs.
- **Fix:**
  - Replace process-local sequence reliance with a 128-bit CSPRNG UUID v4 generator (`generate_uuid_v4()` reading `/dev/urandom` with `version=4`, `variant=RFC4122`, and a PID+atomic+nanosecond fallback).
  - Format run IDs as `imp-<endpoint_id>-<now_ms>-<uuid_v4>`, preserving chronological sorting while ensuring collision resistance across independent processes and threads.
  - Ensure `SqliteStore::open` checks `PRAGMA journal_mode` before issuing `PRAGMA journal_mode = WAL;` to avoid unnecessary startup write-lock contention across concurrent CLI processes.

---

## 2. Idempotent Audit Outbox & Crash-Window Recovery
- **Files:** `crates/arx-core/src/lib.rs` (optional `AuditSink` default method `append_idempotent`), `crates/arx-store/src/audit.rs`, `crates/arx-store/src/migrations.rs` (`V8`), `crates/arx-store/src/sqlite.rs`.
- **Fixes:**
  1. **Globally Unique Event IDs:** `enqueue_audit_outbox_tx` generates `obx-<uuid_v4>` instead of process-local `OUTBOX_SEQ`.
  2. **Idempotent JSONL Delivery (`JsonlAuditSink`):**
     - `append_idempotent(outbox_id, input)` refreshes tail state (`seq_no`, `prev_hash`, and seen `_outbox_id`s) from disk before appending, embeds `_outbox_id` in the redacted JSONL payload, and skips duplicate appends if `outbox_id` is already present in the hash-chained log.
  3. **In-Flight Claiming & Dead-Lettering (`V8` migration):**
     - `V8` adds `claimed_at_ms` and `dead_lettered_at_ms` columns to `audit_outbox` (preserving V1–V7 untouched).
     - `flush_audit_outbox` atomically claims eligible rows (`status IN ('PENDING', 'FAILED') AND attempts < 5`) inside `BEGIN IMMEDIATE` as `IN_FLIGHT`, delivers idempotently, and marks `DELIVERED`, `FAILED` (for retry), or `DEAD_LETTER` (when `attempts >= 5`).
     - Reclaims stale `IN_FLIGHT` rows if a process crashed mid-flush, and exposes `list_audit_outbox` for observability.
  4. **Honest Delivery Guarantee:** Documented as **transactional outbox in SQLite + idempotent at-least-once delivery to JSONL** (not cross-store two-phase commit).

---

## 3. Verification Plan
1. 20+ independent CLI processes running simultaneous `arx impact analyze` on same and different endpoints, plus multi-threaded tests.
2. Crash-window tests (before SQLite commit, after commit/before JSONL append, after JSONL append/before `DELIVERED` update, during retry, during concurrent flush, and dead-letter transition).
3. Populated `V6 -> V7 -> V8` migration and rollback verification.
4. Full `cargo fmt --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, and clean-DB real CLI E2E.
