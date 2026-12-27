# APIResilience-X — Authoritative Project Specification & Architecture (Phase 0)

**Status:** Phase 0 Complete — **STOPPED awaiting explicit user approval for Phase 1**  
**Owner:** Master Orchestrator  
**Date:** 2026-12-26  
**Workspace:** `/home/tejas/APIResilience-X`

---

## 1. Product Vision & Scope

**APIResilience-X** (`arx`) is a deterministic, fail-closed API resilience engine that:
1. Probes and fingerprints external HTTP/JSON APIs (`arx-probe`).
2. Detects multi-dimensional structural, type, semantic, header, status, and latency drift while filtering ephemeral noise (`arx-drift`).
3. Scores semantic compatibility and consumer-to-endpoint-to-field blast radius (`arx-drift`).
4. Synthesizes deterministic, sandboxed adapters for safe, lossless drifts—while strictly rejecting unsafe repairs (`arx-adapter`).
5. Proves contract preservation via golden/negative/edge regression validation before promotion, with tamper-evident audit logging and `< 100 ms` atomic rollback (`arx-store`, `arx-cli`).

---

## 2. Authoritative Technology Stack (`DEC-001`)

| Layer | Approved Choice | Verification Status |
| :--- | :--- | :--- |
| **Core Language** | **Native Rust** (`rustc 1.100.1` / `cargo 1.100.1`) | `TESTED RESULT` (verified installed on Ubuntu 24.04.5 LTS `x86_64`) |
| **Blood Language** | **REJECTED (`NO-GO`)** | `BLOCKER` (unaudited pre-alpha TLS, ownership soundness gaps, missing local compiler/`clang 16+`) |
| **HTTP / TLS** | `reqwest` + `axum` / `hyper` + `rustls` (TLS 1.2/1.3, no OpenSSL C deps) | `RECOMMENDATION` |
| **Async & Concurrency** | `tokio` (`Semaphore`, per-phase timeouts, full-jitter backoff) | `RECOMMENDATION` |
| **JSON & Schema** | `serde`, `serde_json`, `jsonschema` (Draft 2020-12) | `RECOMMENDATION` |
| **Persistence & Audit** | `rusqlite` (`sqlite3 3.45.1` verified installed, WAL mode) + append-only SHA-256 hash-chained JSONL | `TESTED RESULT` / `RECOMMENDATION` |
| **Adapter Sandbox** | **Tier 1:** Pure-data `TransformOp` AST (default); **Tier 2:** `wasmtime` crate or `bwrap` (`bubblewrap 0.9.0` verified installed) | `TESTED RESULT` / `RECOMMENDATION` |

---

## 3. System Architecture (Modular Monolith)

Single 6-crate Cargo workspace compiling to one native ELF binary (`arx`) with a strict acyclic dependency DAG:

- `arx-core`: Domain DTOs (`ApiEndpoint`, `BehaviourFingerprint`, `SchemaSnapshot`, `DriftEvent`, `CompatibilityVerdict`, `DependencyGraphNode`/`Edge`, `AdapterSpec`, `AuditEntry`), `CompatibilityClass`, `TransformOp` AST, and port traits (`HttpTransport`, `Clock`, `StateStore`, `AuditSink`, `AdapterSandbox`).
- `arx-probe`: Bounded async HTTP/TLS prober, SSRF/DNS-pinning guard, `ShapeTrie` fingerprinter, JSON Schema inferrer.
- `arx-drift`: 6-dimension drift detector, noise filter, `SemanticCompatibilityClassifier`, Tarjan-SCC `BlastRadiusImpactScorer`.
- `arx-adapter`: `DeterministicAdapterSynthesizer`, 7 unsafe-repair rejection gates, Tier-1 AST sandbox + optional Tier-2 `wasmtime`/`bwrap` runner, `ContractInvariantValidator` (`I1..I6`).
- `arx-store`: `rusqlite` WAL store (`endpoints`, `schema_snapshots`, `drift_events`, `field_usages`, `adapter_versions`) + `fsync`-backed SHA-256 hash-chained JSONL audit log.
- `arx-cli`: `clap` CLI (`probe`, `diff`, `impact`, `adapt`, `validate`, `audit`) + optional local `axum` reverse-proxy (`arx serve`) + offline `demo` binary.

---

## 4. Core Algorithms & Unified Contracts

1. **Behaviour Fingerprinting:** Canonical `BTreeMap`/`ShapeTrie` over RFC 6901 + `[*]` paths (capped at `D_max = 32`), nearest-rank latency quantiles ($p_{50}, p_{95}, p_{99}$, MAD, IQR), Shannon-entropy ephemeral-ID tagging ($H_{\text{norm}} \ge 0.90$), enum sketches ($K_{\text{enum}} = 32$), pagination & error envelope detection.
2. **Multi-Dimensional Drift Detection:** 6 dimensions (Structural, Type, Semantic/Range, Header/Auth, Status, Latency) with volatile-header/ephemeral-ID/array-order filtering, binomial sparse-absence gate ($P_{\text{chance}} > 0.05$), normalized Jaro-Winkler + type-Jaccard rename matching ($\text{sim} \ge 0.75$), and MAD/p95 latency breach detection.
3. **Semantic Compatibility (`DEC-003`):** 4-state worst-case lattice (`NON_BREAKING < SOFT_BREAKING < AMBIGUOUS < HARD_BREAKING`) with weakest-link confidence:
   - $C_{\text{total}} \ge 0.90$ + Tier-0 lossless DSL + response-only + non-critical endpoint → eligible for autonomous synthesis & validation.
   - $0.70 \le C_{\text{total}} < 0.90$ → candidate-only (human review required).
   - $C_{\text{total}} < 0.70$ → `AMBIGUOUS` (adapter blocked).
4. **Dependency Impact Scoring (`DEC-004`):** Noisy-OR per-consumer impact + Tarjan-SCC transitive propagation ($\alpha = 0.70$), scaled to `0..=100`:
   - `0–24`: `P3_LOW / BENIGN`
   - `25–49`: `P2_MEDIUM / LOW_WARNING`
   - `50–79`: `P1_HIGH / HIGH_ADAPTABLE`
   - `80–100`: `P0_CRITICAL / CRITICAL_UNSAFE_OR_MANUAL`
5. **Safe Adapter Generation (`DEC-005`):** Pure, total, terminating `TransformOp` AST (`MapStatus`, `UnwrapEnvelope`, `WrapEnvelope`, `RenameField`, `CoerceChecked`, `InjectDefault`). Hard-rejected on all 7 unsafe criteria (`UNSAFE_AUTH_BOUNDARY`, `LOSSY_COERCION`, `FABRICATION_FORBIDDEN`, `AMBIGUOUS_MAPPING`, `MASKING_UPSTREAM_FAILURE`, `UNSAFE_MUTATION_REQUEST`, `NON_DETERMINISTIC_OP`).
6. **Regression Validation:** All 6 invariants (`I1` schema conformance, `I2` golden no-regression, `I3` negative-case preservation, `I4` determinism, `I5` idempotence, `I6` $\le 1\text{ ms}$ / $4\times$ memory) must pass before promotion.

---

## 5. Security & Fail-Closed Invariants

- **Network & Parser (`INV-1.1`–`INV-1.8`):** SSRF IPv4/IPv6 CIDR denylist, single-lookup DNS pinning, `https://`-only & redirect lockdown in production, `rustls` TLS 1.2/1.3, 4 MiB/16 MiB streaming byte caps, `depth <= 64` JSON limit (no XML/YAML), CRLF header sanitization.
- **Secrets (`INV-2.1`–`INV-2.4`):** `secrecy::SecretString` transport-only injection; zero secrets or unredacted PII in SQLite/logs.
- **Sandbox & Approval (`INV-3.1`–`INV-4.3`):** Zero `eval`/shell/FS/network in adapters; SHA-256 hash pinning verified at load time; Tier 2 human approval for semantic/lossy/`wasmtime`/`bwrap`/critical endpoints.
- **Resilience, Audit & Rollback (`INV-5.1`–`INV-8.2`):** Bounded per-phase timeouts, idempotency-gated jittered backoff, `<= 10%` retry budget, per-`(tenant_id, endpoint_id)` circuit breakers & bulkheads, `fsync`-backed hash-chained audit logs, and atomic SQLite + `ArcSwap` rollback (`< 100 ms`) with 5-minute anti-flapping cooldown.

---

## 6. Measurable QA Gates & Specialist Reports

- **Release Gates (`G-01`–`G-09`):** `8/8` scenarios (`S1–S8`) classified accurately, `0/100` (`0.0%`) false positives (`FP-1..FP-5`), `5/5` (`100%`) unsafe repairs rejected (`U1–U5`), `0/50` post-activation contract violations, `< 100 ms` rollback, `<= 5.0 ms` p95 proxy overhead, `<= 15.0 s` offline deterministic `axum` + `rusqlite` demo.
- **Authoritative Specialist Deliverables:**
  - [RESEARCH_AGENT_REPORT.md](file:///home/tejas/APIResilience-X/docs/agents/RESEARCH_AGENT_REPORT.md)
  - [SYSTEMS_AGENT_REPORT.md](file:///home/tejas/APIResilience-X/docs/agents/SYSTEMS_AGENT_REPORT.md)
  - [ARCHITECTURE_AGENT_REPORT.md](file:///home/tejas/APIResilience-X/docs/agents/ARCHITECTURE_AGENT_REPORT.md)
  - [ALGORITHM_AGENT_REPORT.md](file:///home/tejas/APIResilience-X/docs/agents/ALGORITHM_AGENT_REPORT.md)
  - [SECURITY_AGENT_REPORT.md](file:///home/tejas/APIResilience-X/docs/agents/SECURITY_AGENT_REPORT.md)
  - [QA_AGENT_REPORT.md](file:///home/tejas/APIResilience-X/docs/agents/QA_AGENT_REPORT.md)
