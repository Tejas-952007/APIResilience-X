# APIResilience-X — Phase 5.7 Adversarial Test Results

## 1. Workspace Verification Suite
Executed `cargo fmt --check && cargo check --workspace && cargo test --workspace && cargo clippy --workspace --all-targets --all-features -- -D warnings`:
- `cargo fmt --check`: **exit 0**
- `cargo check --workspace`: **exit 0**
- `cargo test --workspace`: **exit 0** — **55 passed, 0 failed, 0 ignored**:
  - `arx-adapter`: 2 passed
  - `arx-cli`: 21 integration passed (`health_and_startup`: 2, `observer_and_simulator`: 2, `phase3_intelligence`: 2, `phase4_6_security`: 4, `phase4_recovery`: 3, `phase5_impact`: 2, `phase5_6_remediation`: 6)
  - `arx-core`: 12 passed
  - `arx-drift`: 4 unit + 5 `algorithm_audit` passed
  - `arx-probe`: 5 unit + 1 `http_security` passed
  - `arx-store`: 5 passed
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: **exit 0** (0 warnings)

## 2. Independent Adversarial Probes (Outside `crates/`)
1. **Genuine V6-to-V7 Migration & Rollback (`python3` + `sqlite3` + `arx migrate`):**
   - Clean V6 DB with legacy `ep-leg`, `svc-leg`, `e-leg`, `imp-leg-1000`: `arx migrate` -> `rc=0`, second `arx migrate` -> `rc=0`, `dependency graph` -> `nodes=2, edges=1, evidence_ref=None`, `impact inspect` -> `is_historical_reproduction=False`.
   - Duplicate-edge V6 DB: `arx migrate` -> `rc=1`, `SELECT MAX(version) FROM schema_migrations` -> `6` (clean rollback).
2. **Evidence Provenance CLI Rejection:**
   - `OBSERVED_RUNTIME_ACCESS` with `obs-missing`: `rc=1` (rejected).
   - `ADAPTER_TRANSFORMATION` with `adp-missing`: `rc=1` (rejected).
   - `MANUAL_DECLARATION`: `rc=0`, persisted as `MANUAL_DECLARATION`.
3. **Multi-Process Concurrent `arx impact analyze` (6 parallel workers):**
   - `5/6` exited `rc=0` with `run_id`s `imp-ep-1-1798315599910-0001`, `...913-0001`, `...914-0001`, `...915-0001`, `...916-0001`; `1/6` exited `rc=1` under parallel SQLite contention, confirming `IMPACT_RUN_SEQ` is process-local (`-0001`).
