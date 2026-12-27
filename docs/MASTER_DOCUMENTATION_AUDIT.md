# APIResilience-X — Master Documentation Audit (Phase 0)

**Date:** 2026-12-27  
**Repository:** `/home/tejas/APIResilience-X` (no `git remote` configured yet; repository name `APIResilience-X`)

---

## 1. Implemented Architecture & Six-Crate Workspace

| Crate | Source Files | Core Responsibilities & Public Types |
| --- | --- | --- |
| `arx-core` | `config.rs`, `error.rs`, `json_depth.rs`, `models.rs`, `ports.rs`, `redaction.rs`, `lib.rs` | `ArxConfig`, `ArxError`, `enforce_json_max_depth` (`64`), `RedactedString`, `HttpTransport`, `StateStore`, `AuditSink`, `AdapterSandbox`, `Clock`, `TransformOp`, `BehaviourFingerprint`, `ExplainableDriftReport`, `DependencyNode`, `DependencyEdge`, `ImpactAnalysisRun`, `ImpactRunSnapshot`, `AdapterProposal`, `RegressionReport` |
| `arx-probe` | `lib.rs`, `observer.rs` | `BoundedHttpClient` (SSRF IPv4/IPv6 + DNS rebinding + redirect restrictions + streaming body cap + timeouts), `ApiObserver` (live HTTP observation, JSON depth enforcement, header/error redaction, SQLite + audit persistence) |
| `arx-drift` | `fingerprint.rs`, `structural.rs`, `semantic.rs`, `operational.rs`, `compatibility.rs`, `impact.rs`, `report.rs`, `lib.rs` | `FingerprintBuilder` (`[*]` array folding, quantiles, MAD, Shannon entropy, ephemeral IDs, format tags), `BehaviouralDriftEngine`, `ImpactAnalysisEngine` (BFS/DFS bounded traversal, diamond lattice, adapter protection verification, immutable `ImpactRunSnapshot`), `validate_json_against_schema` |
| `arx-adapter` | `synthesizer.rs`, `validator.rs`, `interpreter.rs`, `regression.rs`, `lib.rs` | `AdapterSynthesizer`, `validate_adapter_spec`, `compute_ops_sha256`, `RestrictedTransformInterpreter` (pure-data `TransformOp` execution with RFC 6901 pointer traversal & `i64` precision guard), `RegressionEngine` |
| `arx-store` | `sqlite.rs`, `migrations.rs`, `audit.rs`, `lib.rs` | `SqliteStore` (WAL, `BEGIN IMMEDIATE` migrations V1–V8, atomic outbox), `JsonlAuditSink` (SHA-256 hash-chained append-only JSONL log + cross-process `AuditFileLock` + idempotent `_outbox_id` delivery) |
| `arx-cli` | `main.rs`, `lib.rs`, `api.rs`, `simulator.rs`, `tui.rs` | `arx` CLI (13 subcommands including `tui`), Axum Control Plane (20 `/api/*` routes + `/healthz` + `/readyz` + static UI), 3 simulated HTTP services (`Customer :9101`, `Payment :9102`, `Inventory :9103`, 8 scenarios), Ratatui TUI |

---

## 2. Persistence & Audit (SQLite V1–V8)
- 18 operational tables across V1–V8 (`endpoints`, `schema_snapshots`, `drift_events`, `field_usages`, `adapter_versions`, `audit_log`, `observations`, `behaviour_fingerprints`, `adapter_proposals`, `adapter_validations`, `adapter_state_history`, `adapter_regressions`, `dependency_nodes`, `dependency_edges`, `impact_runs`, `impact_findings`, `impact_run_snapshots`, `audit_outbox`).
- `audit_outbox` is written atomically in the same SQLite transaction as mutations and flushed idempotently to `audit/arx-audit.jsonl` (`PENDING` → `IN_FLIGHT` → `DELIVERED` / `DEAD_LETTER`).

---

## 3. Control Plane API & Frontend
- **Axum Routes:** `/healthz`, `/readyz`, `/api/overview`, `/api/sim/services`, `/api/sim/scenario`, `/api/sim/reset`, `/api/endpoints` (`GET`/`POST`), `/api/observe`, `/api/observations`, `/api/fingerprint`, `/api/diff`, `/api/dependencies` (`GET`), `/api/dependencies/nodes`, `/api/dependencies/edges`, `/api/impact/analyze`, `/api/impact/history`, `/api/impact/reproduce`, `/api/adapters`, `/api/adapters/propose`, `/api/adapters/:id/{validate,regress,approve,reject,activate}`, `/api/adapters/rollback`, `/api/adapters/apply`, `/api/audit`, `/`, `/assets/:file`.
- **Frontend (`web/`):** React 18 + TypeScript + Vite Graphite/Burnt Orange workspace with 9 views (`Overview`, `Dependency Topology`, `API Observability`, `Drift Intelligence`, `Impact Analysis`, `Adapter & Recovery`, `Simulator Management`, `Audit & Evidence`, `Docs & Reference`), `TopologyGraph`, `GuidedAcademy` (7 missions), and `RecoveryWizard` (6 stages).

---

## 4. Documentation Gaps & Known Limitations
- Existing `docs/` contains phase reports and audits, not a cohesive standalone engineering reference site deployable to GitHub Pages.
- **Known Limitations:**
  - `arx-probe` blocks private/loopback HTTP by default unless `--allow-local-http` is passed.
  - `TransformOp` wildcard `[*]` pointers are rejected by `RestrictedTransformInterpreter` (not silently ignored).
  - Live Chrome DevTools interactive walkthrough was not executed in this session (`chrome_devtools` MCP unavailable).
  - No `git remote` is configured yet; GitHub Pages `base: '/APIResilience-X/'` assumes repository name `APIResilience-X`.
