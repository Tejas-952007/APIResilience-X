# Problem Statement & Market Impact — APIResilience-X

## 1. Official Hackathon Context
- **Event:** HackWave 3.0 — Problem Statement 3: *The Internet After the API*
- **Core Challenge:** Software systems rely on third-party HTTP/JSON APIs (payments, identity, inventory, CRM). Upstream providers frequently ship **undocumented breaking changes**—renaming fields (`name` → `display_name`), removing required properties (`email`), altering numeric types or units (`amount_cents` int → dollars float), or throttling traffic (`HTTP 429` / `503`).

## 2. Why Existing Approaches Fail
1. **Static OpenAPI / Swagger Linters:** Operate only at build time on declared spec files; completely blind when an upstream server changes behaviour without updating its spec.
2. **Traditional API Gateways / Reverse Proxies:** Require manual configuration or emergency code redeploys; provide zero automated semantic drift detection or downstream blast-radius mapping.
3. **LLM Auto-Code-Generation:** Generating and executing arbitrary adapter code at runtime introduces severe security, hallucination, and injection risks.

## 3. Target Users & Market Impact
- **Target Personas:** Backend Engineers, Platform/SRE Teams, and API Integrators managing multi-vendor microservices.
- **Operational Impact:** Eliminates silent production crashes from undocumented schema drift, quantifies exact downstream blast radius before deployment, and replaces risky emergency hotfixes with auditable, reversible (`< 100 ms` rollback) pure-data compatibility adapters.
- **Honest Note:** No fabricated SLA/dollar-loss figures are claimed; all impact metrics in this project are measured directly from our 8-scenario simulator suite and E2E test harness.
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
# Verified Benchmarks & Live Demo Evidence — APIResilience-X

All metrics below were directly executed and verified on `2026-12-27`:

- **Rust Workspace Verification (`cargo test --workspace`, `clippy -D warnings`, `fmt --check`):** `PASS` (exit `0`, zero warnings, `unsafe_code = "forbid"`).
- **Frontend Verification (`cd web && npm run test:academy && npm run build`):** `12/12` unit tests passed (`engine.test.mjs`, `recoveryWizard.test.mjs`, `topology.test.mjs`), `53` Vite modules built cleanly.
- **Full E2E Script (`./scripts/demo_e2e.sh`):** `9/9` stages passed:
  - Rename drift (`name` → `display_name`) detected as `SOFT_BREAKING` (`confidence=0.95`, `impact=59/100`).
  - Pre-adapter blast radius: `overall_impact_score=55`, `blast_radius_count=2` (`crm-sync`, `checkout-wf` `UNPROTECTED`).
  - Post-adapter recovery: `"name": "Ada Lovelace"` restored; `overall_impact_score=0`, `blast_radius_count=0` (`FULLY_PROTECTED`).
  - Unrecoverable `required_field_removed` drift safely rejected (`MISSING_FIELD_NO_SAFE_DEFAULT`).
  - `47` SHA-256 hash-chained audit entries persisted.
- **Recorded Video Demo:** `demo/apiresilience-x-demo.mp4` (`104.5s`, `1920x1080` H.264 MP4) showing Overview 6 Headline KPIs, `429` operational failure graphs, Topology Map, 6-Stage Recovery Wizard, and Audit Chain.
# Limitations, Future Scope & Research References — APIResilience-X

## 1. Honest Current Limitations
- **On-Demand Probing:** Observations are triggered via Web UI, HTTP API, CLI (`arx observe`), or external cron; there is no built-in background polling daemon yet.
- **Authenticated Upstream Headers:** Public `https://` endpoints and local simulators (`--allow-local-http`) work out-of-the-box; a UI/config flow for injecting `Authorization: Bearer` secret references from env/vault is not yet implemented.
- **Control-Plane Transformation:** Payload recovery runs via `/api/adapters/apply` and `arx adapter apply`; transparent inline reverse-proxy routing is not yet enabled.

## 2. Future Scope (Phase 8 Roadmap)
1. **Background Polling Scheduler:** Configurable `tokio::time::interval` worker for continuous autonomous probing and alerting.
2. **Env / Vault Secret-Ref Injection:** Zero-persistence `SecretString` header injection for authenticated enterprise third-party APIs.
3. **Inline Reverse-Proxy Gateway Mode:** Drop-in Axum reverse proxy applying active `TransformOp` adapters to live production traffic transparently.
4. **Protocol Expansion:** Extend behavioural fingerprinting and drift detection to gRPC/Protobuf and GraphQL schemas.

## 3. Verified Research & Technical References
1. **Hyrum's Law** — H. Wright & T. Winters (2017): https://www.hyrumslaw.com/
2. **Parallel Change (Expand & Contract)** — M. Fowler (2014): https://martinfowler.com/bliki/ParallelChange.html
3. **RFC 6901: JSON Pointer** — IETF (2013): https://datatracker.ietf.org/doc/html/rfc6901
4. **JSON Schema Draft 2020-12** — JSON Schema Org (2020): https://json-schema.org/specification
5. **OWASP SSRF Prevention Cheat Sheet** — OWASP Foundation: https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html
