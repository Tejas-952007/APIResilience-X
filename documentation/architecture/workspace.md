# Six-Crate Rust Workspace Architecture

APIResilience-X is structured as a strict acyclic 6-crate Cargo workspace (`Cargo.toml`) with `#![forbid(unsafe_code)]` (`unsafe_code = "forbid"`) and `#![warn(missing_docs)]` (`missing_docs = "warn"`) enforced across all crates.

## 1. Crate Dependency Graph

```mermaid
flowchart TD
  CLI[arx-cli] --> CORE[arx-core]
  CLI --> PROBE[arx-probe]
  CLI --> DRIFT[arx-drift]
  CLI --> ADAPTER[arx-adapter]
  CLI --> STORE[arx-store]
  PROBE --> CORE
  DRIFT --> CORE
  ADAPTER --> CORE
  STORE --> CORE
```

Notice that `arx-probe`, `arx-drift`, `arx-adapter`, and `arx-store` **never depend on each other** — they depend exclusively on `arx-core` traits and domain models. Only `arx-cli` composes all subsystems together.

---

## 2. Crate Responsibilities

| Crate | Path | Responsibility |
| --- | --- | --- |
| `arx-core` | `crates/arx-core/` | Domain types (`ApiEndpoint`, `ApiObservation`, `BehaviourFingerprint`, `ExplainableDriftReport`, `DependencyNode`, `DependencyEdge`, `ImpactAnalysisRun`, `AdapterProposal`, `TransformOp`), `ArxError`, `ArxConfig`, `enforce_json_max_depth`, `RedactedString`, and port traits (`HttpTransport`, `StateStore`, `AuditSink`, `AdapterSandbox`, `Clock`). |
| `arx-probe` | `crates/arx-probe/` | SSRF-hardened `BoundedHttpClient` (`reqwest` + `rustls`), DNS resolution & IPv4/IPv6 special-purpose filtering, streaming body-size enforcement, and `ApiObserver`. |
| `arx-drift` | `crates/arx-drift/` | `FingerprintBuilder`, `detect_structural_drift`, `detect_semantic_drift`, `detect_operational_drift`, `classify_report`, `ImpactAnalysisEngine`, and Draft 2020-12 JSON Schema validation. |
| `arx-adapter` | `crates/arx-adapter/` | `AdapterSynthesizer`, `validate_adapter_spec`, `compute_ops_sha256`, `RestrictedTransformInterpreter`, and `RegressionEngine`. |
| `arx-store` | `crates/arx-store/` | `SqliteStore` (SQLite WAL, `BEGIN IMMEDIATE` migrations V1–V8, transactional `audit_outbox`) and `JsonlAuditSink` (SHA-256 hash chain + cross-process `AuditFileLock`). |
| `arx-cli` | `crates/arx-cli/` | `arx` CLI binary (`main.rs`), Axum Control Plane API + static UI server (`api.rs`), 3 simulated external services (`simulator.rs`), and Ratatui terminal UI (`tui.rs`). |

---

## 3. Request & Data Lifecycle

1. **Observation Ingestion:** `ApiObserver::observe` validates the target URL, executes a bounded HTTP request, checks `json_max_depth` (`64`), redacts sensitive headers/query strings/error messages, persists to SQLite `observations`, and appends an `OBSERVATION_CAPTURED` audit entry.
2. **Baseline & Drift:** `FingerprintBuilder::from_observations` builds deterministic `BehaviourFingerprint`s persisted in `behaviour_fingerprints`. `BehaviouralDriftEngine::analyze_fingerprints` produces `ExplainableDriftReport`.
3. **Impact Propagation:** `ImpactAnalysisEngine::analyze` traverses `dependency_nodes` and `dependency_edges`, verifies any active adapter via `verify_active_adapter_ready`, and atomically commits `impact_runs`, `impact_findings`, `impact_run_snapshots`, and `audit_outbox`.
4. **Adapter Recovery:** `AdapterSynthesizer::synthesize` emits a `PROPOSED` `AdapterProposal`, which must pass `validate_adapter_spec`, `RegressionEngine::run`, explicit human `approve`, and `activate` before `RestrictedTransformInterpreter` can apply it.
