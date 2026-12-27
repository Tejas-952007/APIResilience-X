# APIResilience-X — Phase 5.8 Security Report

**Scope:** Concurrency, Run ID Collision Resistance, and Audit Log Integrity.

---

## 1. Security & Integrity Controls

1. **Cryptographically Strong Run & Outbox IDs:** `new_uuid_v4()` (`crates/arx-core/src/lib.rs`) uses `/dev/urandom` (122 bits of CSPRNG entropy) with zero `unsafe` code (`unsafe_code = "forbid"`), preventing cross-process ID collisions and predictable ID enumeration.
2. **Cross-Process Audit Hash-Chain Protection:** During initial 20-process testing, concurrent CLI processes racing on `arx-audit.jsonl` triggered `audit hash chain broken at seq_no 9`. Adding `AuditFileLock` (`O_CREAT | O_EXCL` lockfile) + disk tail refresh (`read_tail_state`) serialized cross-process appends, yielding 20/20 clean hash-chained entries.
3. **Crash-Window Idempotency & Dead-Lettering:**
   - Crash before SQLite commit: neither business row nor outbox row is persisted.
   - Crash after SQLite commit / before JSONL append: `PENDING` or stale `IN_FLIGHT` row is reclaimed on retry.
   - Crash after JSONL append / before `DELIVERED` update: `append_idempotent` detects `_outbox_id` in `arx-audit.jsonl` and marks `DELIVERED` without duplicating the entry.
   - Persistent sink failure: transitions to `DEAD_LETTER` at `attempts == 5` with `last_error` and `dead_lettered_at_ms` preserved in SQLite.

## 2. Residual Limitations
- If a process is `SIGKILL`ed while holding `AuditFileLock` (`arx-audit.jsonl.lock`), the stale lockfile must be cleared after the 10-second timeout or by an operator (stale-PID lock stealing is intentionally not performed without OS `flock` to avoid race conditions).
- Cross-store delivery remains **idempotent at-least-once** rather than distributed two-phase commit.
