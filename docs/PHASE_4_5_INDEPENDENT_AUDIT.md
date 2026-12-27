# Phase 4.5 Independent Security & Recovery Audit — APIResilience-X

**Role:** Independent Adversarial Auditor  
**Audit Date:** 2026-12-26  
**Workspace:** `/home/tejas/APIResilience-X`  
**Executive Verdict:** **CONDITIONAL PASS** — Core synthesis, pure-data AST interpreter, SQLite transactional lifecycle, and real CLI recovery workflow work end-to-end, but **2 HIGH** and **3 MEDIUM** findings should be remediated before Phase 5 or production use.

---

## 1. Classified Audit Findings (With Exact File & Line References)

### HIGH
1. **`[HIGH]` `artifact_sha256` Pin Is Not Verified at Load or Execution Time**
   - **Location:** `crates/arx-adapter/src/validator.rs:30-130`, `crates/arx-adapter/src/interpreter.rs:21-35`
   - **Verified Fact:** `AdapterSynthesizer::synthesize` computes `artifact_sha256 = compute_ops_sha256(&ops)` (`synthesizer.rs:178`) and `SqliteStore::save_adapter_proposal` persists it. However, neither `validate_adapter_spec` nor `RestrictedTransformInterpreter::apply_http` recomputes `compute_ops_sha256(&spec.transform_ops)` to verify equality with `spec.artifact_sha256`.
   - **Attack / Failure Scenario:** If `payload_json` in SQLite is tampered with (or a modified `AdapterSpec` is loaded with a stale `artifact_sha256`), `RestrictedTransformInterpreter` executes the altered `transform_ops` without detecting the integrity mismatch.

2. **`[HIGH]` CLI `arx adapter regress` Uses Permissive `{"type": "object"}` Schema & `approve` Does Not Require Passed Regression**
   - **Location:** `crates/arx-cli/src/main.rs:845-910`
   - **Verified Fact:** In `AdapterAction::Regress` (`main.rs:861`), the CLI hardcodes `let schema = serde_json::json!({"type": "object"});` and passes `&[]` for `baseline_samples`. Any transformed JSON object passes `{"type": "object"}`, even if a required field was not restored. Additionally, `AdapterAction::Approve` does not query `adapter_validations` to confirm a `passed = 1` regression exists before transitioning `Validated -> Approved`.
   - **Distinction:** `crates/arx-cli/tests/phase4_recovery.rs:76-84` & `159` passed a strict `consumer_schema` and `base_bodies` directly to `RegressionEngine::run`, so the *library* engine enforces contract schemas, while the *CLI* `regress` subcommand currently uses a permissive placeholder schema.

### MEDIUM
3. **`[MEDIUM]` `RenameField` Does Not Traverse `[*]` Array Wildcards**
   - **Location:** `crates/arx-adapter/src/interpreter.rs:95-190`
   - **Verified Fact:** `get_at_path`, `remove_at_path`, and `insert_at_path` only operate on `Value::Object`. If a drift occurs inside an array (e.g. `"/items[*]/display_name"` → `"/items[*]/name"`), `remove_at_path` returns `None` and leaves the array element unchanged.

4. **`[MEDIUM]` `Int -> Float` Coercion Precision Loss Above $2^{53}$**
   - **Location:** `crates/arx-adapter/src/interpreter.rs:148-156`
   - **Verified Fact:** `let f = i as f64;` converts any `i64` without bounding $|i| \le 2^{53}$ (`9_007_199_254_740_992`). Coercing large 64-bit integers silently loses precision.

5. **`[MEDIUM]` `AdapterAction::Apply` Does Not Re-Verify `validation_status == Passed` or `artifact_sha256`**
   - **Location:** `crates/arx-cli/src/main.rs:955-975`
   - **Verified Fact:** `Apply` checks `lifecycle_state = 'ACTIVE'` via `active_adapter_for_endpoint` and passes `active.spec` to `RestrictedTransformInterpreter::apply` without re-checking `validation_status` or `artifact_sha256`.

### LOW
6. **`[LOW]` Audit Append Occurs Outside the SQLite State Transition Transaction**
   - **Location:** `crates/arx-cli/src/main.rs` (`AdapterAction::Propose`, `Validate`, `Approve`, `Reject`, `Activate`, `Rollback`)
   - **Verified Fact:** `SqliteStore::transition_adapter_state` commits to SQLite first, and `main.rs` subsequently calls `let _ = audit.append(...)`. If `audit.append` fails (e.g., disk full or permission error), the SQLite state change remains committed and the audit failure is ignored.

7. **`[LOW]` `rollback_active_adapter` Performs Direct `ROLLED_BACK -> ACTIVE` SQL Update**
   - **Location:** `crates/arx-store/src/sqlite.rs:460-490`, `crates/arx-core/src/models.rs:725-742`
   - **Verified Fact:** `AdapterLifecycleState::can_transition_to` does not include `(RolledBack, Active)`, while `rollback_active_adapter` restores `previous_adapter_id` directly via SQLite `UPDATE` inside `BEGIN IMMEDIATE` and records `'ROLLED_BACK' -> 'ACTIVE'` in `adapter_state_history`.

### PASS (Verified Controls)
- **`[PASS]` Adapter Safety Gates:** `AdapterSynthesizer::synthesize` (`synthesizer.rs:28-174`) rejects `HardBreaking`, `AuthSchemeChanged`, `NumericScaleShifted`, `SchemaFieldRemoved`, `FieldAmbiguousAbsence`, `429`/`5xx`, and `DefaultValueChanged`, and routes `Ambiguous` / `< 0.90` confidence to `Tier2HumanApprovalRequired`.
- **`[PASS]` Pure-Data Execution & `2xx`-Only Guard:** `RestrictedTransformInterpreter::apply_http` (`interpreter.rs:21-35`) refuses non-`2xx` HTTP statuses and executes strictly over `serde_json::Value` with `unsafe_code = "forbid"`.
- **`[PASS]` Transactional Concurrency & History:** `SqliteStore::transition_adapter_state` (`sqlite.rs:297-422`) uses `Mutex` + `TransactionBehavior::Immediate`, ensuring at most one `ACTIVE` adapter per endpoint and immutable `adapter_state_history`.

---

## 2. Real CLI End-to-End Verification Output

Executed against live local `arx sim start` (`127.0.0.1:19101..19103`) and a fresh temporary SQLite DB + JSONL audit log:

```text
=== 1. SIM HEALTH ===
{"customer":{"scenario":"baseline","service":"customer","status":"ok"},"inventory":{"scenario":"baseline","service":"inventory","status":"ok"},"payment":{"scenario":"baseline","service":"payment","status":"ok"}}
=== 2. REGISTER & BASELINE OBSERVE ===
{"endpoint_id":"cust-u1","status":"registered"}
=== 3. INJECT DRIFT & OBSERVE CHANGED ===
{"scenario":"rename_name_to_display_name","service":"customer"}
CHANGED_BODY={"display_name":"Ada Lovelace","email":"ada@example.com","id":"usr_1","tier":"enterprise"}
=== 4. PROPOSE, VALIDATE, REGRESS, APPROVE, ACTIVATE ===
PROPOSED_ID=adp-cust-u1-v1-af567175
{"id":"adp-cust-u1-v1-af567175","state":"VALIDATED"}
{"passed":true,"total_cases":7,"passed_cases":7}
{"id":"adp-cust-u1-v1-af567175","state":"APPROVED","actor":"audit-op"}
{"id":"adp-cust-u1-v1-af567175","state":"ACTIVE"}
=== 5. APPLY ACTIVE ADAPTER TO CHANGED RESPONSE ===
{"email":"ada@example.com","id":"usr_1","name":"Ada Lovelace","tier":"enterprise"}
=== 6. ROLLBACK & HISTORY & AUDIT ===
{"restored":null,"rolled_back":"adp-cust-u1-v1-af567175"}
6
20 /tmp/arx_p45_cli_80384/audit/arx-audit.jsonl
```

---

## 3. Investigation of Earlier Phase 4 Exit Code 101 Failures

1. **`task-461` (`E0599` in `crates/arx-cli/tests/phase4_recovery.rs:102`):**
   - *Root Cause:* `SqliteStore::save_fingerprint` is a `StateStore` trait method, and `arx_core::StateStore` was not imported in `phase4_recovery.rs`.
   - *Fix & Coverage:* Added `use arx_core::StateStore;`; subsequent `cargo test --workspace` compiled and passed all 3 tests in `phase4_recovery.rs`.
2. **`task-473` (`clippy::cloned-ref-to-slice-refs` in `crates/arx-cli/tests/phase4_recovery.rs:159`):**
   - *Root Cause:* `&[drifted_body.clone()]` triggered `clippy -D warnings`.
   - *Fix & Coverage:* Replaced with `std::slice::from_ref(&drifted_body)`; subsequent `cargo clippy --workspace --all-targets --all-features -- -D warnings` exited `0`.

---

## 4. Workspace Verification Output (Read-Only Re-Run)

- `cargo fmt --check`: **exit 0**
- `cargo check --workspace`: **exit 0**
- `cargo test --workspace`: **exit 0** — **43 passed, 0 failed** (`arx-adapter`: 2, `arx-cli` integration: 9, `arx-core`: 12, `arx-drift`: 4 + 5 `algorithm_audit`, `arx-probe`: 5 + 1 `http_security`, `arx-store`: 5)
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: **exit 0** (0 warnings)

---

## 5. Recommendation

**CONDITIONAL PASS:** Phase 4's core architecture and safety invariants are sound, but before proceeding to Phase 5 (or any production-like proxy mode), we recommend a brief **Phase 4.6 Remediation** to close the two `HIGH` findings (`artifact_sha256` load-time verification and enforcing real baseline/consumer schemas in `arx adapter regress` + regression-passed check before `approve`).
