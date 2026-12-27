# APIResilience-X — Recovery Failure Root Cause Investigation

**Date:** 2026-12-27  
**Endpoint:** `cust-user-1` (`GET /users/usr_1`)  
**Observed Error:** `MISSING_FIELD_NO_SAFE_DEFAULT: cannot synthesize missing '/name'`

---

## 1. Verified Data Flow Trace

1. **Simulator State (`GET /api/sim/services`):**
   - Customer API (`http://127.0.0.1:9101`) is reachable with `active_scenario: "rename_name_to_display_name"`.
   - `crates/arx-cli/src/simulator.rs` (`customer_get_user`) returns:
     `{"id":"usr_1","display_name":"Ada Lovelace","email":"ada@example.com","tier":"enterprise"}`.

2. **Stored Observations (`GET /api/observations?endpoint_id=cust-user-1&limit=3`):**
   - `obs-1798377380754-0001` (`observed_at_ms: 1798377380754`): `{"display_name":"Ada Lovelace","email":"ada@example.com","id":"usr_1","tier":"enterprise"}` (drifted)
   - `obs-1798374263985-0002` (`observed_at_ms: 1798374263985`): `{"email":"ada@example.com","id":"usr_1","name":"Ada Lovelace","tier":"enterprise"}` (baseline)
   - `obs-1798374236325-0001` (`observed_at_ms: 1798374236325`): `{"email":"ada@example.com","id":"usr_1","name":"Ada Lovelace","tier":"enterprise"}` (baseline)

3. **Contaminated Baseline Fingerprint (`fp-cust-user-1-6a554887a6c5`):**
   - `Save Baseline Fingerprint` (`POST /api/fingerprint` with `limit: 3`) was executed **after** the drifted observation (`obs-1798377380754-0001`) was already persisted.
   - `FingerprintBuilder::from_observations` aggregated all 3 observations (2 baseline + 1 drifted), producing a baseline where `/name` had `presence_ratio = 0.6667` (`67%`) and `/display_name` was **already present** in `base_shape` with `presence_ratio = 0.3333` (`33%`).

4. **Drift Detection (`crates/arx-drift/src/structural.rs`, `GET /api/diff?endpoint_id=cust-user-1&limit=1`):**
   - `added = cand_keys.difference(&base_keys)` was **empty** because `/display_name` already existed in the contaminated baseline `base_shape`.
   - `match_renames(&removed, &added, ...)` had no `added` candidate to pair with `/name`.
   - `/name` fell through to Step 3 (`Unmatched Removed Fields`) with `presence_ratio = 0.67 < 1.0` and `P_chance = 0.33 > 0.05`, producing:
     - `drift_kind: "FieldAmbiguousAbsence"`
     - `classification: "AMBIGUOUS"`
     - `rationale: "Optional field '/name' (baseline presence 67%) was absent in 1 sample(s) (P_chance=0.33 > 0.05)"`

5. **Adapter Synthesis (`crates/arx-adapter/src/synthesizer.rs:65-69`):**
   - `AdapterSynthesizer::synthesize` received `DriftKind::FieldAmbiguousAbsence` for `/name` and **correctly** rejected synthesis with:
     `MISSING_FIELD_NO_SAFE_DEFAULT: cannot synthesize missing '/name'`.

---

## 2. Root Cause Summary

- **Is the rename matcher (`structural.rs`) broken for clean baselines?** No — when the baseline contains only healthy observations (`name` at `100%`, `display_name` absent), `match_renames` pairs `/name -> /display_name` as `FieldRenamed` (`SoftBreaking`) and `AdapterSynthesizer` synthesizes `RenameField { from_pointer: "/display_name", to_pointer: "/name" }`.
- **Actual Root Cause:**
  1. **Contaminated Baseline Creation:** The baseline fingerprint (`fp-cust-user-1-6a554887a6c5`) was built from mixed baseline + drifted observations (`limit: 3`), causing `/display_name` to be absorbed into the baseline and `/name` to appear as an optional field (`67%` presence).
  2. **Recovery Wizard UX Gap:** Stage 2 of `RecoveryWizard.tsx` did not explain *why* synthesis was rejected (`MISSING_FIELD_NO_SAFE_DEFAULT`, contaminated baseline vs true field removal) or provide a direct action to return to Observability/Drift Intelligence to reset/re-capture a clean baseline.
