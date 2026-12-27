# APIResilience-X — Phase 5.9 Independent Reliability & Security Audit

**Audit Mode:** Strictly read-only on production source code (`crates/`). Zero source edits made; Phase 6 not started.

---

## 1. Audit Findings

### AUD-5.9-01 — CSPRNG UUID v4 Run IDs & Multi-Process Uniqueness
- **Severity:** INFO / PASS
- **Evidence & Lines:** `crates/arx-core/src/lib.rs:19-49` (`new_uuid_v4`), `crates/arx-drift/src/impact.rs:46` (`imp-{endpoint_id}-{now_ms}-{uuid_v4}`).
- **Reproduction Steps:** Spawned 50 simultaneous CLI `arx impact analyze` processes (25 `ep-a`, 25 `ep-b`) against a single SQLite DB and verified every `run_id` via regex `^imp-ep-[ab]-\d+-[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$` and SQLite row count.
- **Actual Result:** 50/50 exited `0` in `0.65s`; 50/50 unique valid UUID v4 `run_id`s; 50 `impact_runs` & 50 `impact_run_snapshots` persisted.
- **Expected Result:** Collision-resistant UUID v4 run IDs with no overwrites.
- **Verdict:** **VERIFIED** (Note: `/dev/urandom` fallback is explicitly documented as a fallback only, not claiming equivalent CSPRNG entropy.)

### AUD-5.9-02 — `AuditFileLock` Symlink Safety & Stale Lock Limitation
- **Severity:** MEDIUM (Residual Operational Limitation)
- **Evidence & Lines:** `crates/arx-store/src/audit.rs:116` & `211-249` (`AuditFileLock::acquire` via `OpenOptions::new().create_new(true).write(true)`).
- **Reproduction Steps:** Tested 50-process concurrent CLI writes (lock contention serialized cleanly, 110/110 hash-chained JSONL lines valid). Inspected `AuditFileLock`: uses `O_CREAT | O_EXCL` (refuses symlinks without following), 10s timeout, RAII `Drop` cleanup, and does not delete locks held by other processes.
- **Actual Result:** Concurrent appends serialized with 0 hash-chain breaks. However, if a process is terminated with `SIGKILL` while holding `.jsonl.lock`, no PID/ownership recovery exists, so subsequent appends fail after 10s until the stale lockfile is manually removed.
- **Expected Result:** Safe mutual exclusion without corrupting the chain or following symlinks; stale-lock recovery is a documented operational limitation.
- **Verdict:** **PARTIALLY VERIFIED**

### AUD-5.9-03 — Idempotent JSONL Delivery & Corruption Fail-Closed Behavior
- **Severity:** INFO / PASS
- **Evidence & Lines:** `crates/arx-core/src/ports.rs:106-108`, `crates/arx-store/src/audit.rs:110-198` (`append_inner`, `read_tail_state`, `_outbox_id` deduplication).
- **Reproduction Steps:**
  1. Delivered same `outbox_id` twice via `append_idempotent` (`outbox_idempotent_crash_recovery_concurrent_flush_and_dead_letter`): line count remained `4`.
  2. Appended truncated JSON (`{"seq_no":999,"partial":`) to `arx-audit.jsonl` and ran `arx dependency register node`.
  3. Tampered `entry_hash` in `arx-audit.jsonl` and ran `arx dependency register node`.
- **Actual Result:** Truncated tail failed closed (`rc=1`, `corrupt audit entry at line 7`); tampered hash failed closed (`rc=1`, `audit entry hash mismatch at seq_no 1`).
- **Expected Result:** Duplicate `_outbox_id` skipped idempotently; partial/corrupted JSONL fails closed. Actual guarantee is **idempotent at-least-once delivery**, not cross-store two-phase commit.
- **Verdict:** **VERIFIED**

### AUD-5.9-04 — Outbox State Machine, Stale `IN_FLIGHT` Recovery & Batch Partial-Failure Delay
- **Severity:** LOW
- **Evidence & Lines:** `crates/arx-store/src/sqlite.rs:1221-1350` (`flush_audit_outbox`).
- **Reproduction Steps:** Inserted an `IN_FLIGHT` row with `claimed_at_ms = 1000` (>30s stale) and ran `arx dependency register node`. Also tested `AlwaysFailSink` for 5 attempts -> `DEAD_LETTER`. Inspected early `return Err(err)` inside the `for` loop.
- **Actual Result:** Stale `IN_FLIGHT` row reclaimed and transitioned to `(`DELIVERED`, 1)`. Five failures transitioned to `DEAD_LETTER` with `attempts=5` and `last_error` populated. However, if `flush_audit_outbox` claims multiple rows and an earlier row fails, remaining claimed rows stay `IN_FLIGHT` until `STALE_IN_FLIGHT_MS` (`30_000 ms`) elapses.
- **Expected Result:** Bounded retry, stale `IN_FLIGHT` reclamation, and observable `DEAD_LETTER` state without silent deletion.
- **Verdict:** **VERIFIED** (minor 30s delay on batch partial failure noted as `LOW`).

### AUD-5.9-05 — SQLite WAL Initialization & Populated `V6 -> V7 -> V8` Migration
- **Severity:** INFO / PASS
- **Evidence & Lines:** `crates/arx-store/src/sqlite.rs:51-59`, `crates/arx-store/src/migrations.rs:254-292`.
- **Reproduction Steps:** Verified WAL check (`PRAGMA journal_mode;` before `= WAL`) across 50 simultaneous CLI opens (`0` `SQLITE_BUSY` failures). Verified populated `V6 -> V7 -> V8` migration preserves legacy `ep-v6` node.
- **Actual Result:** `50/50` concurrent connections succeeded; `max_version=8`, `preserved_nodes=1`, V1–V7 definitions untouched.
- **Expected Result:** Safe concurrent WAL opens and lossless forward-only migration.
- **Verdict:** **VERIFIED**

### AUD-5.9-06 — Investigation of Previous Phase 5.8 Failures
- **Severity:** INFO / PASS
- **Evidence:**
  1. **Initial Phase 5.8 workspace run (`task-828`, exit `101`):** All 57 tests passed; `cargo clippy -- -D warnings` failed on `clippy::type_complexity` (`crates/arx-store/src/sqlite.rs:1368`) and unused import `StateStore` (`crates/arx-cli/tests/phase5_8_reliability.rs:11`). Fixed by adding `#[allow(clippy::type_complexity)]` and removing the unused import.
  2. **Initial 20-process concurrency test (`rc=1` on all 20 processes):** `audit hash chain broken at seq_no 9` caused by concurrent processes reading the same `seq_no` from `arx-audit.jsonl` before appending. Fixed by `AuditFileLock` (`crates/arx-store/src/audit.rs:211-249`), after which 20/20 and 50/50 concurrent CLI runs passed with unbroken hash chains.
- **Verdict:** **VERIFIED**
