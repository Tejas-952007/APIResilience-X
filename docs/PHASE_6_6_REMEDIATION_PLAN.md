# APIResilience-X — Phase 6.6 Remediation Plan
## Closing Phase 6.5 Findings (`AUD-6.5-01` .. `AUD-6.5-03`)

**Authorization:** GO for Phase 6.6 only. Phase 7 is not started.

---

## 1. Planned Remediations

1. **`AUD-6.5-01` — Approval Actor Validation (`crates/arx-cli/src/api.rs`):**
   - Add `validate_actor(raw: &str) -> Result<String, Response>` enforcing:
     - Trimmed non-empty string (`!trimmed.is_empty()`).
     - Maximum length `64` characters.
     - No ASCII/Unicode control characters (`!trimmed.chars().any(char::is_control)`).
   - Apply uniformly to `adapter_approve_handler`, `adapter_reject_handler`, `adapter_activate_handler`, and `adapter_rollback_handler`, returning `400 Bad Request` on invalid input.

2. **`AUD-6.5-02` — Concurrent Migration Serialization (`crates/arx-store/src/migrations.rs`):**
   - Acquire `conn.transaction_with_behavior(TransactionBehavior::Immediate)` **before** `CREATE TABLE IF NOT EXISTS schema_migrations` and check `already_applied` **inside** the `BEGIN IMMEDIATE` write transaction for each migration.
   - Guarantees simultaneous `arx migrate` and `arx serve` cold-starts serialize cleanly via `busy_timeout` without `UNIQUE constraint failed: schema_migrations.version`, while preserving V1–V8 definitions and rollback safety.

3. **`AUD-6.5-03` — Destructive Action Confirmation & Historical Indicator (`web/src/App.tsx`):**
   - Add an explicit inline confirmation panel for **Approve**, **Activate**, **Reject**, and **Rollback Active** showing adapter/endpoint identity and action consequence, with **Confirm** / **Cancel** controls and `busy` guard.
   - Add an explicit **HISTORICAL SNAPSHOT REPRODUCTION** banner showing `run_id`, formatted UTC timestamp, and `is_historical_reproduction` status whenever a snapshot reproduction is viewed, plus a visible `Working...` state indicator.

---

## 2. Verification Plan
- Actor validation tests (`""`, `"   "`, `"  tejas  "`, `>64` chars, `"a\nb"`, missing `actor`) in `crates/arx-cli/tests/phase6_api.rs`.
- 10-process simultaneous `arx migrate` + `arx serve` cold-start concurrency test on a fresh DB.
- Full `cargo fmt --check`, `cargo check`, `cargo test --workspace`, `cargo clippy -- -D warnings`, `cd web && npm run build`, and `./scripts/demo_e2e.sh`.
