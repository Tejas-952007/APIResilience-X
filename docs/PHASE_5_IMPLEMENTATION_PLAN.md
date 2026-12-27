# Phase 5 Implementation Plan — Dependency Impact Intelligence Engine

**Date:** 2026-12-26  
**Workspace:** `/home/tejas/APIResilience-X`

---

## 1. Architecture & Module Boundaries

- **`arx-core` (`crates/arx-core/src/models.rs`):**
  - Persistent dependency graph entities (`DependencyEntityKind`, `DependencyRelation`, `DependencyEvidenceKind`, `DependencyNode`, `DependencyEdge`) and impact intelligence outputs (`ProtectionStatus`, `ImpactedNodeFinding`, `ImpactAnalysisRun`).
- **`arx-store` (`crates/arx-store/src/migrations.rs`, `sqlite.rs`):**
  - `V6` SQLite migration (`dependency_nodes`, `dependency_edges`, `impact_runs`, `impact_findings`) with foreign keys and indexes.
  - Transactional node/edge registration (`MAX_GRAPH_NODES = 10_000`, `MAX_GRAPH_EDGES = 50_000`), graph inspection, and `ImpactAnalysisRun` persistence.
- **`arx-drift` (`crates/arx-drift/src/impact.rs`):**
  - Deterministic, cycle-safe, bounded (`MAX_HOPS = 16`) `ImpactAnalysisEngine::analyze(...)`.
  - Integrates with Phase 4's `SqliteStore::verify_active_adapter_ready` so only `ACTIVE`, validated, approved, SHA-256-verified, regression-backed adapters count as protection (`FullyProtected`, `PartiallyProtected`, `Unprotected`, `Unknown`).
- **`arx-cli` (`crates/arx-cli/src/main.rs`):**
  - `arx dependency {register-node, register-edge, list, inspect, graph}` and `arx impact {analyze, inspect, history}`.

---

## 2. Impact Propagation & Adapter-Aware Scoring

1. **Direct Impact:** Match `ExplainableDriftReport.explanations` against `DependencyEdge`s targeting the drifted `ExternalEndpoint` (using generalized RFC 6901 pointer matching for `ReadsField`/`WritesField`/`Consumes`).
2. **Adapter Coverage Check:** For each affected node and its broken pointers, check if a verified `ACTIVE` `AdapterProposal` contains `TransformOp`s (`RenameField`, `UnwrapEnvelope`, `WrapEnvelope`, `CoerceChecked`, `MapStatus`) covering those pointers.
   - All pointers covered → `FullyProtected` (residual score `0.0`).
   - Subset covered → `PartiallyProtected`.
   - None covered → `Unprotected`.
   - Evidence confidence `< 0.50` → `Unknown`.
3. **Transitive Propagation (Cycle-Safe):** Iterative BFS/relaxation up to `MAX_HOPS = 16` along reverse dependency edges (`DependsOn`, `Calls`, `Consumes`) with hop attenuation $\alpha = 0.70$, tracking best score per node so cycles terminate deterministically.
4. **Aggregate Metrics:** `overall_impact_score` (`0..=100` -> `ImpactTier`), `overall_confidence`, `evidence_completeness`, `blast_radius_count`, and explicit `unaffected_node_ids`.
