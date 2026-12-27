# Phase 4.6 Security Remediation Plan — APIResilience-X

**Date:** 2026-12-26  
**Workspace:** `/home/tejas/APIResilience-X`  
**Target Audit:** `docs/PHASE_4_5_INDEPENDENT_AUDIT.md`

---

## 1. Remediation Matrix

| Audit ID | Finding | Planned Fix | Target Files |
| :--- | :--- | :--- | :--- |
| **HIGH-1** | `artifact_sha256` not verified at load/execution time | Versioned canonical `compute_ops_sha256` (`arx-transform-v1:...`) verified inside `validate_adapter_spec` and before `RestrictedTransformInterpreter::apply_http`. | `crates/arx-adapter/src/{validator.rs, interpreter.rs}` |
| **HIGH-2** | CLI `regress` used `{"type":"object"}` & `approve` did not require passed regression | Extend `RegressionReport` with `version`, `artifact_sha256`, `consumer_schema_ref`, `baseline_fixture_count`; add SQLite `V5` `adapter_regressions`; require exact `(adapter_id, version, artifact_sha256, passed=1)` inside `transition_adapter_state` `BEGIN IMMEDIATE` tx for `Approved`/`Active`; remove `{"type":"object"}` shortcut in `arx adapter regress`. | `crates/arx-core/src/models.rs`, `crates/arx-store/src/{migrations.rs, sqlite.rs}`, `crates/arx-adapter/src/regression.rs`, `crates/arx-cli/src/main.rs` |
| **MEDIUM-1** | `[*]` array wildcards silently treated as no-op | Explicitly reject wildcard/bracket segments (`*`, `[`, `]`) in `validate_json_pointer`. | `crates/arx-adapter/src/validator.rs` |
| **MEDIUM-2** | `Int -> Float` precision loss above $2^{53}$ | Enforce `\|i\| <= 9_007_199_254_740_992` ($2^{53}$) in `apply_coerce`. | `crates/arx-adapter/src/interpreter.rs` |
| **MEDIUM-3** | `adapter apply` did not re-verify SHA-256, validation, or regression | Add `SqliteStore::verify_active_adapter_ready` checking `Active` state, `ValidationStatus::Passed`, `approval_actor`, `artifact_sha256`, and `adapter_regressions` pass record before `Apply`. | `crates/arx-store/src/sqlite.rs`, `crates/arx-cli/src/main.rs` |
| **LOW-1** | `let _ = audit.append(...)` ignored audit failures | Propagate `audit.append(...)` errors and fail CLI commands if audit persistence fails. | `crates/arx-cli/src/main.rs` |
| **LOW-2** | `ROLLED_BACK -> ACTIVE` missing from `can_transition_to` | Add `(RolledBack, Active)` to `AdapterLifecycleState::can_transition_to` and enforce it in `rollback_active_adapter`. | `crates/arx-core/src/models.rs`, `crates/arx-store/src/sqlite.rs` |
