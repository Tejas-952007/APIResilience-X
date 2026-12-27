# APIResilience-X — Phase 5.6 Remediation Plan
## Closing Phase 5.5 Audit Findings (`AUD-5.5-01` .. `AUD-5.5-08`)

**Scope:** Phase 5.6 only. Preserves Phase 1–4 security guarantees, does not rewrite V1–V6 migrations, and does not begin Phase 6.

---

## 1. Remediation Matrix

| Audit ID | Severity | Target Files | Planned Fix |
| --- | --- | --- | --- |
| `AUD-5.5-01` | **HIGH** | `crates/arx-drift/src/impact.rs` | Enforce `p.spec.endpoint_id == report.endpoint_id` inside `ImpactAnalysisEngine::analyze` (and multi-adapter variant) so cross-endpoint adapters never yield `FullyProtected`. |
| `AUD-5.5-02` | **MEDIUM** | `crates/arx-drift/src/impact.rs` | Replace raw string `starts_with` in `edge_matches_drift` with RFC 6901 segment-aware pointer parsing (`~0`/`~1` unescaping, malformed pointer rejection, segment-boundary prefix match). |
| `AUD-5.5-03` | **MEDIUM** | `crates/arx-drift/src/impact.rs` | Replace ad-hoc `merge_node_state` with a commutative `combine_protection` lattice; clear `protecting_adapter_id` when status is `Unprotected`/`Unknown`; represent mixed protected+unprotected paths as `PartiallyProtected`. |
| `AUD-5.5-04` | **MEDIUM** | `crates/arx-core/src/models.rs`, `crates/arx-store/src/migrations.rs`, `crates/arx-store/src/sqlite.rs` | Add `evidence_ref: Option<String>` (`#[serde(default)]`) to `DependencyEdge`; validate persistence of `ObservedRuntimeAccess` (`observations`) and `AdapterTransformation` (`adapter_proposals`); add V7 unique index on `(from_node_id, to_node_id, relation, COALESCE(field_pointer, ''))`. |
| `AUD-5.5-05` | **MEDIUM** | `crates/arx-core/src/models.rs`, `crates/arx-store/src/migrations.rs`, `crates/arx-store/src/sqlite.rs`, `crates/arx-drift/src/impact.rs` | Add atomic sequence suffix to `run_id`; add `is_historical_reproduction` flag; persist canonical SHA-256-verified `ImpactRunSnapshot` (`impact_run_snapshots` in V7) so historical runs are reproducible even after live graph mutations. |
| `AUD-5.5-06` | **LOW** | `crates/arx-store/src/sqlite.rs` | In `upsert_dependency_node` and `upsert_dependency_edge`, preserve existing `created_at_ms` / `first_observed_ms` inside `payload_json` on conflict while updating `last_observed_ms`. |
| `AUD-5.5-07` | **LOW** | `crates/arx-drift/src/impact.rs` | Propagate uncertainty-weighted residual risk when a low-confidence (`< 0.50`) downstream edge connects to a `FullyProtected` upstream node, distinguishing prevented impact from unknown residual risk. |
| `AUD-5.5-08` | **LOW** | `crates/arx-store/src/migrations.rs`, `crates/arx-store/src/sqlite.rs`, `crates/arx-cli/src/main.rs` | Add `audit_outbox` table in V7; commit SQLite graph/impact mutations atomically with an outbox record, then flush via `flush_audit_outbox` with retry/error tracking. |

---

## 2. Verification & Test Plan

1. Unit & integration tests in `crates/arx-drift/src/impact.rs` and `crates/arx-cli/tests/phase5_6_remediation.rs` covering all 8 findings, diamond graphs, V6-to-V7 migration, concurrent same-millisecond runs, historical reproducibility, and outbox retry recovery.
2. Real CLI E2E against `arx sim start` and clean SQLite DB.
3. Full workspace verification (`cargo fmt --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`).
