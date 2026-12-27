# APIResilience-X — Phase 5.6 Security Report

**Scope:** Security & Integrity Remediation for Phase 5.5 Findings (`AUD-5.5-01` .. `AUD-5.5-08`).

---

## 1. Security Controls Strengthened

1. **Cross-Endpoint Adapter Isolation (`AUD-5.5-01`):** `ImpactAnalysisEngine::analyze` now enforces `adapter.spec.endpoint_id == report.endpoint_id` inside `is_eligible_adapter` (`crates/arx-drift/src/impact.rs`), preventing library callers from accidentally applying an active adapter from one endpoint to another.
2. **RFC 6901 Segment-Boundary Matching (`AUD-5.5-02`):** `parse_rfc6901_segments` rejects malformed pointers (missing leading `/` or invalid `~` escapes) and decodes `~0`/`~1` escapes before segment-level prefix checks, eliminating false-positive/false-negative matching on sibling field names.
3. **Conservative Protection Lattice (`AUD-5.5-03`, `AUD-5.5-07`):** `combine_protection` ensures `Unknown` evidence never downgrades an established `Unprotected` finding, clears `protecting_adapter_id` on `Unprotected`/`Unknown` states, and marks mixed protected/unprotected diamond paths as `PartiallyProtected`. Low-confidence (`< 0.50`) downstream edges over `FullyProtected` upstream nodes propagate explicit residual uncertainty rather than `0.0`.
4. **Evidence Provenance & Uniqueness (`AUD-5.5-04`, `AUD-5.5-06`):** `validate_edge_evidence_tx` enforces foreign-like existence checks against `observations` (`ObservedRuntimeAccess`) and `adapter_proposals` (`AdapterTransformation`), `V7` enforces logical edge uniqueness via `idx_dep_edges_logical_unique`, and `created_at_ms`/`first_observed_ms` are immutable on conflict.
5. **Tamper-Evident Historical Snapshots (`AUD-5.5-05`):** `impact_run_snapshots` stores canonical SHA-256-pinned inputs (`ImpactRunSnapshot`), verified before `reproduce_from_snapshot`. `IMPACT_RUN_SEQ` prevents same-millisecond `run_id` collisions.
6. **Durable Audit Outbox (`AUD-5.5-08`):** Graph and impact mutations commit atomically with an `audit_outbox` row inside SQLite before `flush_audit_outbox` writes to `JsonlAuditSink`, preserving retryable audit intent on sink I/O failure.

---

## 2. Residual Risks
- SQLite and the JSONL audit file remain separate OS-level storage backends; `audit_outbox` provides durable at-least-once recovery rather than single-syscall cross-file atomicity.
- `ConsumerContract` and `TestFixture` `evidence_ref` strings are validated as non-empty identifiers because external contract/fixture registries are not yet stored in SQLite.
