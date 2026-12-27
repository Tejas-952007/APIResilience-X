# APIResilience-X — Phase 5.7 Independent Audit

**Audit Mode:** Strictly read-only on production source code (`crates/`). Zero source edits made; Phase 6 not started.

---

## 1. Per-Scope Audit Findings

### 1.1 Cross-Endpoint Adapter Isolation — **VERIFIED / PASS**
- **Code:** `crates/arx-drift/src/impact.rs:436-441` (`is_eligible_adapter`) checks `adapter.spec.endpoint_id == report.endpoint_id` alongside `Active`, `Passed`, and `approval_actor.is_some()`. Invoked in both `analyze_internal` (`:137`) and `build_snapshot` (`:69`).
- **Adversarial Proof:** `aud_01_cross_endpoint_adapter_cannot_protect_other_endpoint` (`crates/arx-cli/tests/phase5_6_remediation.rs:133-168`) passes an active, validated, approved adapter for `ep-other` with matching `/name` pointer into `ImpactAnalysisEngine::analyze` for `ep-a`; result is `Unprotected` (`blast_radius_count == 1`, `protecting_adapter_id == None`).

### 1.2 RFC 6901 Pointer Matching — **VERIFIED / PASS**
- **Code:** `crates/arx-drift/src/impact.rs:538-578` (`parse_rfc6901_segments`, `edge_matches_drift`) validates leading `/` (or `""`/`"/"`), decodes `~1` -> `/` and `~0` -> `~`, rejects invalid `~` escapes (`None`), and performs segment-slice equality/prefix checks.
- **Adversarial Proof:** `aud_02_rfc6901_segment_matching_blocks_prefix_collisions_and_bad_pointers` (`crates/arx-cli/tests/phase5_6_remediation.rs:171-262`) verifies `/name` does not match `/name_prefix`, `/user` matches `/user/email`, `/a~1b/c~0d` matches escaped path only, and `malformed_no_slash` never matches.

### 1.3 Protection Lattice & Diamond Graphs — **VERIFIED / PASS**
- **Code:** `crates/arx-drift/src/impact.rs:461-528` (`combine_protection`, `merge_node_state`) implements a commutative lattice: `(Unprotected, Unknown) -> (Unprotected, None)`, mixed `FullyProtected`/`PartiallyProtected` + `Unprotected`/`Unknown` -> `PartiallyProtected`, and `Unprotected`/`Unknown` always clear `protecting_adapter_id`.
- **Adversarial Proof:** `aud_03_and_07_diamond_lattice_and_low_confidence_downstream_uncertainty` (`crates/arx-cli/tests/phase5_6_remediation.rs:265-391`) verifies diamond `wf-diamond` (`svc-a` protected + `svc-b` unprotected) evaluates to `PartiallyProtected` without double-counting (`<= 66.51`), and low-confidence (`0.30`) `wf-uncertain` over `FullyProtected` `svc-a` reports `Unknown` with `protecting_adapter_id == None` and non-zero residual uncertainty.

### 1.4 Evidence Provenance & Logical Edge Uniqueness — **VERIFIED / PASS**
- **Code:** `crates/arx-core/src/models.rs:922-923` (`evidence_ref: Option<String>` with `#[serde(default)]`); `crates/arx-store/src/sqlite.rs:867-930` (`validate_edge_evidence_tx`) checks `observations` for `ObservedRuntimeAccess`, `adapter_proposals` for `AdapterTransformation`, non-empty ref for `ConsumerContract`/`TestFixture`, and leaves `ExplicitRegistration`/`ManualDeclaration` distinct. `crates/arx-store/src/migrations.rs:260-261` (`idx_dep_edges_logical_unique`) and `sqlite.rs:964-985` prevent duplicate logical edges.
- **Adversarial Proof:** Verified both in `aud_04_05_06_...` and independent CLI runs (`OBSERVED_RUNTIME_ACCESS` with missing `obs-missing` -> `rc=1`; `ADAPTER_TRANSFORMATION` with `adp-missing` -> `rc=1`; `MANUAL_DECLARATION` preserved as `MANUAL_DECLARATION`).

### 1.5 Historical Reproducibility — **VERIFIED / PASS**
- **Code:** `crates/arx-core/src/models.rs:1010-1031` (`ImpactRunSnapshot`), `crates/arx-drift/src/impact.rs:61-118` (`build_snapshot`, `reproduce_from_snapshot`), `crates/arx-store/src/sqlite.rs:1170-1194` (`get_impact_run_snapshot`), and `crates/arx-cli/src/main.rs:1525-1546` (`arx impact reproduce`).
- **Adversarial Proof:** Verified in `aud_04_05_06_...` (tampered SHA-256 fails closed; live graph mutation does not alter reproduced findings) and real CLI E2E (`arx impact reproduce` reproduced `score=55, blast=2, is_historical_reproduction=true` after adding `extra-svc` to the live graph).

### 1.6 Run ID Uniqueness — **PARTIALLY VERIFIED / CONDITIONAL PASS**
- **Code:** `crates/arx-drift/src/impact.rs:18,47` uses process-local `static IMPACT_RUN_SEQ: AtomicU64 = AtomicU64::new(1)`.
- **Adversarial Proof:** Within one process, same-millisecond runs are unique (`r1.run_id != r2.run_id`). However, an independent 6-process parallel CLI test (`ThreadPoolExecutor`) showed every OS process starts at `-0001` (`imp-ep-1-<ms>-0001`), and 1 of 6 concurrent CLI processes exited `rc=1` under SQLite contention. Adding PID or random/UUID entropy would eliminate cross-process same-ms collisions.

### 1.7 V6 to V7 Migration — **VERIFIED / PASS**
- **Code:** `crates/arx-store/src/migrations.rs:254-283` adds V7 without modifying V1–V6.
- **Adversarial Proof:** Note that the unit test `v6_database_migrates_safely_to_v7_and_deserializes_legacy_edges` in `phase5_6_remediation.rs` only ran `migrate()` on an empty DB. Therefore, Phase 5.7 independently constructed a genuine V6 SQLite DB populated with legacy `endpoints`, `dependency_nodes`, `dependency_edges` (without `evidence_ref`), and `impact_runs` (without `is_historical_reproduction`), then ran `arx migrate`: V7 applied cleanly (`rc=0`), second `arx migrate` was idempotent (`rc=0`), and all legacy rows loaded cleanly. A duplicate-edge V6 DB failed V7 cleanly (`rc=1`) and rolled back to `schema_migrations` version `6`.

### 1.8 Audit Outbox Reliability — **PARTIALLY VERIFIED / CONDITIONAL PASS**
- **Code:** `crates/arx-store/src/sqlite.rs:716-730`, `850-865`, `1080-1095`, `1196-1293` commits SQLite graph/impact mutations atomically with `audit_outbox` (`PENDING`), then `flush_audit_outbox` appends to `JsonlAuditSink` and marks `DELIVERED` (or `FAILED` with `attempts + 1`).
- **Adversarial Proof & Caveat:** `aud_08_audit_outbox_survives_delivery_failure_and_recovers_on_retry` verified `FAILED` persistence and retry recovery (`verify_chain() == 1`). Independent CLI testing (`chmod 555 audit`) showed `bootstrap_storage` fails closed *before* SQLite mutation if the audit dir is already unwritable; if failure occurs during `flush_audit_outbox` after `bootstrap_storage`, the outbox row persists for retry. Cross-store atomicity between SQLite and JSONL is explicitly **not** claimed: a crash after `audit.append` and before `UPDATE audit_outbox` yields at-least-once (duplicate) delivery on retry, and concurrent `flush_audit_outbox` across processes has no cross-process lock.

### 1.9 Earlier Phase 5.6 E2E Exit Code 1 Investigation — **VERIFIED / PASS**
- **Root Cause:** In the first Phase 5.6 CLI E2E script run, all functional assertions passed (`score=55 -> 0`, `reproduce -> 55`, `missing_field -> 95`, `503 -> 81`), and the script exited `1` at the final line (`wc -l < "$WORK/audit/audit.jsonl"`) because `bootstrap_storage` writes the audit log to `arx-audit.jsonl`, not `audit.jsonl`.
- **Verification:** Re-checked `wc -l /tmp/arx_p5_6_e2e/audit/*.jsonl` -> `69 /tmp/arx_p5_6_e2e/audit/arx-audit.jsonl` (`exit 0`).
