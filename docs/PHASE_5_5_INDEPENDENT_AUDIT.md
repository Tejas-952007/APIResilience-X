# APIResilience-X — Phase 5.5 Independent Dependency & Impact Audit

**Audit Verdict:** **CONDITIONAL PASS**  
**Scope:** Read-only independent audit of Phase 5 (Dependency Graph, Evidence Provenance, Impact Propagation, Adapter-Aware Protection, SQLite V6 Persistence, and Real CLI E2E). No source files were modified. Phase 6 was not started.

---

## 1. Executive Assessment

Phase 5 delivers a working, SQLite-backed Dependency Intelligence Graph (`V6` migration), a deterministic cycle-safe `ImpactAnalysisEngine`, and real CLI workflows (`arx dependency ...`, `arx impact ...`) integrated with Phase 4's `verify_active_adapter_ready` gate. Real CLI end-to-end execution against the live local simulator verified rename drift (`name -> display_name`) before and after adapter activation, required-field removal (`email`), JSON type change (`amount_cents`), and HTTP 503 operational failure (`service_unavailable503`), with unrelated components remaining unaffected.

However, the independent code audit identified **1 HIGH**, **4 MEDIUM**, and **3 LOW** findings—primarily around cross-endpoint adapter guardrails in the library API, raw string prefix matching on JSON pointers, multi-path/diamond state merging edge cases, missing structured `evidence_ref` links, and historical run reproducibility.

---

## 2. Findings Summary

| ID | Severity | Title | Location |
| --- | --- | --- | --- |
| AUD-5.5-01 | **HIGH** | `ImpactAnalysisEngine::analyze` does not verify `adapter.spec.endpoint_id == report.endpoint_id` | `crates/arx-drift/src/impact.rs:40-44` |
| AUD-5.5-02 | **MEDIUM** | Raw string `starts_with` in `edge_matches_drift` causes JSON Pointer prefix collisions | `crates/arx-drift/src/impact.rs:371-379` |
| AUD-5.5-03 | **MEDIUM** | `merge_node_state` multi-path/diamond protection & `protecting_adapter_id` inconsistency | `crates/arx-drift/src/impact.rs:329-364` |
| AUD-5.5-04 | **MEDIUM** | Duplicate logical edges permitted & no structured `evidence_ref` field on `DependencyEdge` | `crates/arx-core/src/models.rs:907-929`, `crates/arx-store/src/migrations.rs:212-226` |
| AUD-5.5-05 | **MEDIUM** | Historical reproducibility gap (no persisted drift report / graph snapshot) & millisecond `run_id` collision | `crates/arx-store/src/sqlite.rs:901-958`, `crates/arx-drift/src/impact.rs:297` |
| AUD-5.5-06 | **LOW** | `ON CONFLICT DO UPDATE` overwrites `payload_json` timestamps (`first_observed_ms` / `created_at_ms`) | `crates/arx-store/src/sqlite.rs:733-741`, `849-858` |
| AUD-5.5-07 | **LOW** | Low-confidence transitive edge (`< 0.50`) over `FullyProtected` upstream leaves `residual_score = 0.0` | `crates/arx-drift/src/impact.rs:208-212` |
| AUD-5.5-08 | **LOW** | SQLite mutation commits before JSONL `audit.append` in `arx dependency` / `arx impact` | `crates/arx-cli/src/main.rs:1287-1298`, `1342-1353`, `1472-1488` |

---

## 3. Detailed Technical Findings

### AUD-5.5-01 (HIGH) — Missing `endpoint_id` Check in `ImpactAnalysisEngine::analyze`
- **Source:** `crates/arx-drift/src/impact.rs:40-44`
- **Observation:** `ImpactAnalysisEngine::analyze` filters `verified_active_adapter` by `lifecycle_state == Active`, `validation_status == Passed`, and `approval_actor.is_some()`, but does not check `p.spec.endpoint_id == report.endpoint_id`.
- **Impact:** While `arx-cli` calls `store.verify_active_adapter_ready(&ep)` (which filters SQLite by `endpoint_id`), `ImpactAnalysisEngine::analyze` is a public library function; passing an active adapter from another endpoint with a matching pointer (e.g., `/name`) would falsely mark consumers as `FullyProtected`.

### AUD-5.5-02 (MEDIUM) — JSON Pointer Prefix Collision in `edge_matches_drift`
- **Source:** `crates/arx-drift/src/impact.rs:371-379`
- **Observation:** `dp.starts_with(ptr) || ptr.starts_with(dp)` performs raw string prefix matching.
- **Impact:** An edge watching `/name` falsely matches drift on `/name_prefix` or `/namespace`. Segment-boundary matching (`ptr == dp || dp.starts_with(&format!("{ptr}/")) || ptr.starts_with(&format!("{dp}/"))`) is required.

### AUD-5.5-03 (MEDIUM) — Multi-Path / Diamond `merge_node_state` Inconsistency
- **Source:** `crates/arx-drift/src/impact.rs:329-364`
- **Observation:**
  - `merge_node_state` overwrites `existing.protection_status` whenever `incoming.residual_score > 0.0`, allowing a lower-severity `Unknown` (`confidence < 0.50`) edge to overwrite an `Unprotected` (`95.0`) status.
  - When a `FullyProtected` path (`protecting_adapter_id = Some(adp)`) and an `Unprotected` path meet at a diamond node (e.g., `Workflow C` depending on `Service A` and `Service B`), `protection_status` becomes `Unprotected` while `protecting_adapter_id` remains `Some(adp)`.
  - Note: `raw_score` and `residual_score` use `.max(...)` and `states` is keyed by `node_id`, so diamond graphs do **not** double-count or inflate scores.

### AUD-5.5-04 (MEDIUM) — Duplicate Logical Edges & Missing Structured `evidence_ref`
- **Source:** `crates/arx-core/src/models.rs:907-929`, `crates/arx-store/src/migrations.rs:212-226`
- **Observation:**
  - `dependency_edges` enforces `PRIMARY KEY (edge_id)` but has no `UNIQUE(from_node_id, to_node_id, relation, field_pointer)` constraint, allowing duplicate logical edges under different `edge_id`s.
  - `DependencyEdge` records `evidence_kind`, `confidence`, `first_observed_ms`, `last_observed_ms`, and free-text `note`, but has no structured `evidence_ref` field linking to persisted `observation_id`, `adapter_id`, or contract records.

### AUD-5.5-05 (MEDIUM) — Historical Reproducibility & `run_id` Collision
- **Source:** `crates/arx-store/src/sqlite.rs:901-958`, `crates/arx-drift/src/impact.rs:297`
- **Observation:**
  - `impact_runs` persists the output `ImpactAnalysisRun` JSON, but `ExplainableDriftReport` and graph snapshots are not persisted; historical runs can be inspected (`arx impact inspect`), not re-executed from frozen inputs.
  - `run_id` is `format!("imp-{}-{now_ms}", report.endpoint_id.0)` with plain `INSERT INTO impact_runs`; two runs in the same millisecond for the same endpoint fail with a primary-key constraint error.

### AUD-5.5-06..08 (LOW)
- **AUD-5.5-06:** `upsert_dependency_node` and `upsert_dependency_edge` preserve `created_at_ms` / `first_observed_ms` in SQL columns on conflict, but overwrite `payload_json` (which readers deserialize).
- **AUD-5.5-07:** A transitive edge with `confidence < 0.50` over a `FullyProtected` upstream node sets `ProtectionStatus::Unknown` while propagating `residual_score = 0.0`, excluding it from `blast_radius_count`.
- **AUD-5.5-08:** In `crates/arx-cli/src/main.rs`, SQLite writes commit before `audit.append(...)`; an audit sink I/O failure returns `ExitCode::FAILURE` while the SQLite mutation remains committed.

---

## 4. Real CLI End-to-End Verification

Executed against a clean SQLite DB and live `arx sim start` processes (`127.0.0.1:19101..19103` and `127.0.0.1:19131..19133`):

1. **Rename Drift (`name -> display_name`) on `cust-user-1`:**
   - Before adapter: `score: 55`, `tier: P1_HIGH`, `blast: 2` (`crm-sync` direct hop=1 `UNPROTECTED` res=55.25; `checkout-wf` transitive hop=2 `UNPROTECTED` res=38.67); `billing-svc` and `unrelated-dash` unaffected.
   - After `adapter propose` -> `validate` -> `regress` (explicit schema) -> `approve` -> `activate` (`adp-cust-user-1-v1-0f115640`): `score: 0`, `tier: P3_LOW`, `blast: 0`; `crm-sync` and `checkout-wf` both `FULLY_PROTECTED` (`res=0.0`).
2. **Required Field Removed (`email`) on `cust-user-1`:**
   - `score: 95`, `tier: P0_CRITICAL`, `blast: 1` (`billing-svc` `UNPROTECTED` `res=95.0`).
3. **JSON Type Changed (`amount_cents`) on `pay-1`:**
   - `score: 95`, `tier: P0_CRITICAL`, `blast: 1` (`ledger-svc` `UNPROTECTED` `res=95.0`).
4. **Operational Failure (`service_unavailable503`) on `inv-1`:**
   - `score: 81`, `tier: P0_CRITICAL`, `blast: 1` (`warehouse-svc` `UNPROTECTED` `res=80.75`); `unrelated-dash` unaffected.
   - Verified `arx impact history` and `arx impact inspect` roundtrip.

*(Note: During CLI testing, `--allow-local-http` was required on `arx observe` because `ARX_ALLOW_INSECURE_HTTP_LOCAL` is not bound as a clap env var on `Observe`, and simulator JSON scenario deserialization uses `serde(rename_all = "snake_case")` so `ServiceUnavailable503` expects `"service_unavailable503"`.)*

---

## 5. Workspace Verification Suite

Executed `cargo fmt --check && cargo check --workspace && cargo test --workspace && cargo clippy --workspace --all-targets --all-features -- -D warnings`:

- `cargo fmt --check`: **exit 0**
- `cargo check --workspace`: **exit 0**
- `cargo test --workspace`: **exit 0** (**49 passed, 0 failed** across `arx-core` [12], `arx-store` [5], `arx-probe` [5 + 1], `arx-drift` [4 + 5], `arx-adapter` [2], `arx-cli` [15])
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: **exit 0** (0 warnings)

---

## 6. Missing Test Coverage Identified

Independent tests that should be added in remediation:
1. Diamond graph test (`API -> Service A -> Workflow C`, `API -> Service B -> Workflow C`) asserting non-double-counted scores and consistent `protection_status` / `protecting_adapter_id`.
2. Cross-endpoint adapter isolation test directly on `ImpactAnalysisEngine::analyze`.
3. Segment-boundary JSON pointer test (`/name` vs `/name_prefix`).
4. Graph resource-limit tests (`MAX_GRAPH_NODES = 10_000`, `MAX_GRAPH_EDGES = 50_000`, `MAX_HOPS = 16`).
5. Same-millisecond `save_impact_run` collision test and `first_observed_ms` preservation test.

---

## 7. Phase 6 Readiness Recommendation

**Recommendation:** **CONDITIONAL GO / Remediate AUD-5.5-01..05 before Phase 6** (or address in a brief Phase 5.6 hardening pass). Core architecture, SQLite V6 persistence, cycle-safe traversal, and Phase 4 adapter-aware gating are sound, and all 49 workspace tests pass cleanly.
