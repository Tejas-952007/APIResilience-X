# APIResilience-X — Phase 5.6 Implementation Report
## Impact Intelligence Remediation (`AUD-5.5-01` .. `AUD-5.5-08`)

**Status:** Complete  
**Scope:** Phase 5.6 only (Phase 6 not started)

---

## 1. Remediation Summary

| Finding | Severity | Resolution & File References |
| --- | --- | --- |
| `AUD-5.5-01` | **HIGH** | Added `is_eligible_adapter` in `crates/arx-drift/src/impact.rs` enforcing `adapter.spec.endpoint_id == report.endpoint_id` alongside `Active`, `Passed`, and `approval_actor.is_some()`. |
| `AUD-5.5-02` | **MEDIUM** | Implemented `parse_rfc6901_segments` (validating leading `/` and `~0`/`~1` escapes) and segment-aware `edge_matches_drift` in `crates/arx-drift/src/impact.rs`, preventing prefix collisions like `/name` vs `/name_prefix`. |
| `AUD-5.5-03` | **MEDIUM** | Replaced ad-hoc state merging with `combine_protection` lattice in `crates/arx-drift/src/impact.rs`; `Unknown` never overwrites `Unprotected`, `protecting_adapter_id` is cleared on `Unprotected`/`Unknown`, and mixed protected+unprotected/unknown paths yield `PartiallyProtected`. |
| `AUD-5.5-04` | **MEDIUM** | Added `#[serde(default)] pub evidence_ref: Option<String>` to `DependencyEdge` (`crates/arx-core/src/models.rs`), `validate_edge_evidence_tx` + logical uniqueness check in `crates/arx-store/src/sqlite.rs`, and `idx_dep_edges_logical_unique` in `V7` (`crates/arx-store/src/migrations.rs`). |
| `AUD-5.5-05` | **MEDIUM** | Added atomic sequence suffix `IMPACT_RUN_SEQ` to `run_id`, `is_historical_reproduction: bool` on `ImpactAnalysisRun`, `ImpactRunSnapshot` (`crates/arx-core/src/models.rs`), `impact_run_snapshots` table (`V7`), `build_snapshot`/`reproduce_from_snapshot` (`crates/arx-drift/src/impact.rs`), and `arx impact reproduce` (`crates/arx-cli/src/main.rs`). |
| `AUD-5.5-06` | **LOW** | Updated `upsert_dependency_node_tx` and `upsert_dependency_edge_tx` (`crates/arx-store/src/sqlite.rs`) to preserve `created_at_ms` / `first_observed_ms` in both SQL columns and `payload_json` on conflict. |
| `AUD-5.5-07` | **LOW** | Updated transitive propagation in `crates/arx-drift/src/impact.rs` so low-confidence (`< 0.50`) edges over `FullyProtected` upstream nodes propagate uncertainty-weighted residual risk (`raw * 0.70 * crit_w * (1.0 - conf)`) under `ProtectionStatus::Unknown`. |
| `AUD-5.5-08` | **LOW** | Added `audit_outbox` table (`V7`), `upsert_dependency_node_audited`, `upsert_dependency_edge_audited`, `save_impact_run_with_snapshot_audited`, and `flush_audit_outbox` (`crates/arx-store/src/sqlite.rs`) wired into `crates/arx-cli/src/main.rs`. |

---

## 2. Verification & Test Results

### New Adversarial Tests (`crates/arx-cli/tests/phase5_6_remediation.rs`)
1. `aud_01_cross_endpoint_adapter_cannot_protect_other_endpoint`
2. `aud_02_rfc6901_segment_matching_blocks_prefix_collisions_and_bad_pointers`
3. `aud_03_and_07_diamond_lattice_and_low_confidence_downstream_uncertainty`
4. `aud_04_05_06_edge_uniqueness_evidence_timestamps_reproducibility_and_v6_migration`
5. `aud_08_audit_outbox_survives_delivery_failure_and_recovers_on_retry`
6. `v6_database_migrates_safely_to_v7_and_deserializes_legacy_edges`

### Workspace Verification Suite
Executed `cargo fmt && cargo fmt --check && cargo check --workspace && cargo test --workspace && cargo clippy --workspace --all-targets --all-features -- -D warnings`:
- `cargo fmt --check`: **exit 0**
- `cargo check --workspace`: **exit 0**
- `cargo test --workspace`: **exit 0** (**55 passed, 0 failed** — `arx-core`: 12, `arx-store`: 5, `arx-probe`: 5 + 1, `arx-drift`: 4 + 5, `arx-adapter`: 2, `arx-cli`: 21 [`health_and_startup`: 2, `observer_and_simulator`: 2, `phase3_intelligence`: 2, `phase4_6_security`: 4, `phase4_recovery`: 3, `phase5_impact`: 2, `phase5_6_remediation`: 6])
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: **exit 0** (0 warnings)

### Real CLI E2E Verification
Executed against clean SQLite DB + `arx sim start`:
- `rename_name_to_display_name` on `cust-user-1`: `score=55, blast=2` -> after `adapter propose -> validate -> regress -> approve -> activate`: `score=0, blast=0` (`FULLY_PROTECTED`).
- Live graph mutated (`extra-svc` added on `/name`), then `arx impact reproduce --id <run_id>` reproduced `score=55, blast=2, is_historical_reproduction=true`.
- `required_field_removed`: `score=95`; `service_unavailable503`: `score=81`; `arx-audit.jsonl` recorded `69` entries.

---

## 3. Remaining Limitations
- Cross-store atomicity between SQLite (`audit_outbox`) and the external JSONL file (`arx-audit.jsonl`) uses at-least-once outbox delivery rather than two-phase commit; if the JSONL write fails after SQLite commit, the CLI returns failure while retaining the `FAILED` outbox row for retry on the next `flush_audit_outbox` call.
