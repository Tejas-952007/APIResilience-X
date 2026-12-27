# Technical Architecture & Methodology — APIResilience-X

## 1. Six-Crate Acyclic Rust Workspace (`unsafe_code = "forbid"`)
- `arx-core`: Domain DTOs (`BehaviourFingerprint`, `ExplainableDriftReport`, `DependencyNode`/`Edge`, `AdapterProposal`, `TransformOp`, `ImpactRunSnapshot`), port traits, `enforce_json_max_depth(64)`, and secret redaction.
- `arx-probe`: `BoundedHttpClient` + `ApiObserver` enforcing SSRF IPv4/IPv6/NAT64/link-local blocks, DNS rebinding protection, redirect lockdown, streaming body caps, and URL/header secret redaction.
- `arx-drift`: `FingerprintBuilder`, `BehaviouralDriftEngine`, and `ImpactAnalysisEngine`.
- `arx-adapter`: `AdapterSynthesizer`, `validate_adapter_spec`, `RestrictedTransformInterpreter`, and `RegressionEngine`.
- `arx-store`: `SqliteStore` (WAL mode, `BEGIN IMMEDIATE` migrations `V1–V8`, `18` tables) + transactional `audit_outbox` + cross-process `AuditFileLock` flushing idempotently to `audit/arx-audit.jsonl`.
- `arx-cli`: 13 CLI subcommands + Axum Control Plane (`:8080`, 20+ `/api/*` routes) + 3 HTTP simulators (`:9101–:9103`) + 8-tab Ratatui TUI + React 18 TypeScript console (`web/`).

## 2. Core Algorithmic Methodology
1. **Behavioural Fingerprinting:** Canonical `BTreeMap` / `ShapeTrie` over RFC 6901 pointers with `[*]` array folding (max depth `32`), nearest-rank `p50/p95/p99` latency quantiles, MAD, Shannon-entropy ephemeral-ID tagging, enum sketches, and pagination/error envelope detection.
2. **Multi-Dimensional Drift Detection:** Compares recent observations against saved baseline across Structural, Semantic, and Operational (`429`/`503`/latency) dimensions; filters ephemeral noise; applies binomial sparse-absence gating and Jaro-Winkler + type-Jaccard rename matching.
3. **Dependency Impact & Blast Radius:** Traverses persistent directed graph (`CONSUMES`, `DEPENDS_ON`, `READS_FIELD`, etc.), performs segment-aware RFC 6901 pointer matching, verifies active adapter endpoint isolation + `artifact_sha256`, and stores an immutable `ImpactRunSnapshot` for historical reproduction.
4. **Safe Pure-Data Adapter Recovery:** Synthesizes deterministic `TransformOp` ASTs (`RenameField`, `CopyField`, `SetDefault`, etc.) sealed with canonical `artifact_sha256`, enforces 7 unsafe-repair rejection gates, validates against Consumer JSON Schema in `RegressionEngine`, and requires explicit actor-attributed human approval before activation.
