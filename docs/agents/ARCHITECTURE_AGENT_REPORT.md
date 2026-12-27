# APIResilience-X — System Architecture Specification

**Agent:** AGENT C — ARCHITECTURE ENGINEER  
**Workspace:** `/home/tejas/APIResilience-X`  
**Date:** 2026-12-26  
**Target Stack:** Native Rust (`rustc 1.100.1` / `cargo 1.100.1` on Linux `x86_64`)

> **Quality Control Legend:** Every major technical claim in this document is tagged with one of:  
> `VERIFIED FACT` | `TESTED RESULT` | `RECOMMENDATION` | `ASSUMPTION` | `UNKNOWN` | `BLOCKER`

---

## 1. Executive Summary & Architectural Style

- **[VERIFIED FACT]** Per the Phase 0 Systems & Blood Feasibility Report (`docs/agents/SYSTEMS_AGENT_REPORT.md`), Blood was ruled **NO-GO** due to unaudited pre-alpha TLS, ownership-checker soundness gaps, and missing local toolchain (`blood`, `clang 16+`, `wasm-ld`).
- **[TESTED RESULT]** The host environment (`Ubuntu 24.04.5 LTS`, `x86_64`) already has `rustc 1.100.1`, `cargo 1.100.1`, `gcc 13.3.0`, `sqlite3 3.45.1`, and `bubblewrap 0.9.0` (`bwrap`) installed and operational.
- **[RECOMMENDATION]** Build **APIResilience-X** as a **clean modular monolith (single Cargo workspace, library-first)** compiling to a single native ELF binary (`arx`). Avoid microservices, message brokers, and multi-process orchestration: all pipeline stages (Probe → Fingerprint → Drift/Compatibility → Impact Graph → Adapter Generation → Sandbox → Validation → Audit) run in-process with typed Rust interfaces, bounded `tokio` concurrency, and ACID SQLite persistence.
- **[RECOMMENDATION]** Support two operational modes from the same binary:
  1. **CLI / CI Gate Mode** (`arx probe`, `arx diff`, `arx impact`, `arx adapt`, `arx validate`) for scheduled checks and CI pipelines.
  2. **Optional Local Proxy / Daemon Mode** (`arx serve`) using `axum` + `hyper` + `rustls` to passively observe live consumer field usage and apply validated response/request adapters inline.

```mermaid
flowchart LR
    CLI["arx CLI / axum Proxy (arx-cli)"] --> Probe["Probe & Fingerprint (arx-probe)"]
    Probe -->|"SchemaSnapshot + BehaviourFingerprint"| Store["SQLite + JSONL Audit (arx-store)"]
    Probe -->|"Snapshots"| Drift["Drift & Compatibility + Impact Graph (arx-drift)"]
    Store -->|"Baseline + Dependency Graph"| Drift
    Drift -->|"DriftEvent + CompatibilityVerdict"| Adapter["Adapter Gen + Sandbox + Validator (arx-adapter)"]
    Adapter -->|"AdapterSpec + ValidationRun"| Store
    CLI -->|"Inline Transform"| Adapter
```

---

## 2. Module Boundaries & Rust Workspace Layout

**[RECOMMENDATION]** Organize the codebase as a 6-crate Cargo workspace under `crates/`. This enforces compile-time module boundaries without network/IPC overhead.

```text
APIResilience-X/
├── Cargo.toml                  # Workspace manifest (resolver = "2")
├── crates/
│   ├── arx-core/               # Pure domain types, error taxonomy, port traits, JSON Pointer utils
│   ├── arx-probe/              # Bounded async HTTP/TLS prober, behaviour fingerprinter, schema inferrer
│   ├── arx-drift/              # Structural/behavioural diff, compatibility scorer, impact graph
│   ├── arx-adapter/            # Declarative transform DSL/AST, sandbox runner, regression validator
│   ├── arx-store/              # rusqlite (SQLite 3.45.1 WAL) + atomic hash-chained JSONL audit log
│   └── arx-cli/                # Clap CLI + optional axum/hyper/rustls local proxy daemon
└── docs/
```

### 2.1 Crate Responsibilities & Strict Dependency DAG

| Crate | Core Responsibility | Allowed Internal Deps | Key External Crates | Label |
| :--- | :--- | :--- | :--- | :--- |
| `arx-core` | Canonical domain structs, typed IDs, `ArxError`, port traits (`HttpTransport`, `Clock`, `StateStore`, `AuditSink`, `AdapterSandbox`), JSON Pointer matcher | *None* | `serde`, `serde_json`, `thiserror`, `sha2` | `RECOMMENDATION` |
| `arx-probe` | Bounded HTTP probing (`Semaphore`, per-phase timeouts, jittered retries), latency/header/error fingerprinting, JSON Schema inference & normalization | `arx-core` | `reqwest` (`rustls-tls`), `tokio`, `jsonschema` | `RECOMMENDATION` |
| `arx-drift` | Structural JSON/Schema diffing, semantic compatibility scoring (`0..100` + `Breaking`/`Additive`/`Compatible`), consumer-to-endpoint-to-field impact traversal | `arx-core` | `serde_json`, `jsonschema` | `RECOMMENDATION` |
| `arx-adapter` | Deterministic transform AST synthesis, Tier-1 in-process AST sandbox, optional Tier-2 `bwrap`/`wasmtime` runner, golden-sample regression validator | `arx-core` | `serde_json`, `jsonschema` *(optional `wasmtime` feature)* | `RECOMMENDATION` |
| `arx-store` | SQLite schema migrations, parameterized queries, WAL connection management, append-only hash-chained JSONL audit writer, atomic snapshot files | `arx-core` | `rusqlite`, `serde_json`, `tokio` | `RECOMMENDATION` |
| `arx-cli` | Dependency wiring, CLI subcommands, exit codes, and optional `axum` reverse-proxy sidecar with circuit-breaker fallback | All 5 library crates | `clap`, `axum`, `hyper`, `rustls`, `tokio`, `tracing` | `RECOMMENDATION` |

- **[RECOMMENDATION]** **Zero-Cycle Rule:** `arx-probe`, `arx-drift`, `arx-adapter`, and `arx-store` MUST NOT depend on one another; all cross-module data flows through `arx-core` DTOs and traits, wired only in `arx-cli`.

---

## 3. Communication Contracts (Traits, DTOs & Schemas)

### 3.1 Core Port Traits (`arx-core`)

**[RECOMMENDATION]** Model all side-effecting boundaries (HTTP I/O, time, persistence, sandboxing) as lean Rust traits so unit and integration tests can inject deterministic in-memory implementations without external network calls.

```rust
// crates/arx-core/src/ports.rs

#[async_trait::async_trait]
pub trait HttpTransport: Send + Sync {
    async fn execute(&self, req: ProbeRequest) -> Result<ProbeResponse, ArxError>;
}

pub trait Clock: Send + Sync {
    fn now_utc_ms(&self) -> i64;
}

pub trait StateStore: Send + Sync {
    fn save_snapshot(&self, snap: &SchemaSnapshot) -> Result<(), ArxError>;
    fn latest_snapshot(&self, endpoint_id: &EndpointId) -> Result<Option<SchemaSnapshot>, ArxError>;
    fn save_fingerprint(&self, fp: &BehaviourFingerprint) -> Result<(), ArxError>;
    fn save_drift_events(&self, events: &[DriftEvent]) -> Result<(), ArxError>;
    fn list_field_usages(&self, endpoint_id: &EndpointId) -> Result<Vec<DependencyGraphEdge>, ArxError>;
    fn save_adapter(&self, spec: &AdapterSpec) -> Result<(), ArxError>;
}

pub trait AuditSink: Send + Sync {
    fn append(&self, entry: AuditEntryInput) -> Result<AuditEntry, ArxError>;
}

pub trait AdapterSandbox: Send + Sync {
    fn apply(
        &self,
        spec: &AdapterSpec,
        payload: &serde_json::Value,
        limits: SandboxLimits,
    ) -> Result<serde_json::Value, ArxError>;
}
```

### 3.2 Inter-Module Pipeline Contracts

| Stage Transition | Producer | Consumer | Typed Contract / DTO | Key Invariants | Label |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Probe → Store & Drift** | `arx-probe` | `arx-store`, `arx-drift` | `ProbeObservation { endpoint, snapshot: SchemaSnapshot, fingerprint: BehaviourFingerprint }` | `canonical_hash` is SHA-256 of normalized JSON Schema; `captured_at_ms` monotonic per run. | `RECOMMENDATION` |
| **Drift → Scorer** | `arx-drift::diff` | `arx-drift::scorer` | `Vec<DriftEvent>` | Every `DriftEvent` carries RFC 6901 `json_pointer`, `DriftKind`, and `old_value`/`new_value` JSON fragments. | `RECOMMENDATION` |
| **Scorer + Graph → Adapter** | `arx-drift` | `arx-adapter` | `DriftAssessment { verdict: CompatibilityVerdict, events: Vec<DriftEvent>, impact: ImpactReport }` | `CompatibilityVerdict` is deterministic for identical `(baseline, current, graph)` inputs. | `RECOMMENDATION` |
| **Adapter → Sandbox → Validator** | `arx-adapter::gen` | `arx-adapter::sandbox`, `arx-adapter::validator` | `AdapterSpec` + `Vec<GoldenSample>` | Validator executes `AdapterSpec` inside `AdapterSandbox` against golden baselines and asserts `jsonschema::is_valid` against consumer-expected schema. | `RECOMMENDATION` |
| **All Stages → Audit** | Any crate via `AuditSink` | `arx-store::audit` | `AuditEntryInput { actor, action, resource_id, payload }` | Never mutates or deletes prior entries; returns hash-chained `AuditEntry`. | `RECOMMENDATION` |

### 3.3 Wire/Export JSON Schema Example (`CompatibilityVerdict`)

**[RECOMMENDATION]** All pipeline DTOs derive `serde::Serialize` and `serde::Deserialize` for CLI `--json` output and CI artifact export:

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "CompatibilityVerdict",
  "type": "object",
  "required": ["verdict_id", "endpoint_id", "overall_level", "score_0_to_100", "recommended_action"],
  "properties": {
    "verdict_id": { "type": "string" },
    "endpoint_id": { "type": "string" },
    "overall_level": { "enum": ["Compatible", "AdditiveOnly", "BehaviouralWarning", "Breaking"] },
    "score_0_to_100": { "type": "integer", "minimum": 0, "maximum": 100 },
    "breaking_reasons": { "type": "array", "items": { "type": "string" } },
    "affected_consumers": { "type": "array", "items": { "type": "string" } },
    "recommended_action": { "enum": ["None", "Monitor", "GenerateAdapter", "BlockRelease"] }
  },
  "additionalProperties": false
}
```

---

## 4. Core Data Models (`arx-core`)

**[RECOMMENDATION]** Use strong newtype IDs (`EndpointId(String)`, `SnapshotId(String)`, `AdapterId(String)`) and integer millisecond timestamps (`i64`) to avoid floating-point precision issues.

```rust
// crates/arx-core/src/models.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiEndpoint {
    pub endpoint_id: EndpointId,
    pub service_name: String,
    pub method: HttpMethod,           // GET, POST, PUT, PATCH, DELETE
    pub path_template: String,        // e.g. "/v1/orders/{order_id}"
    pub base_url: String,             // HTTPS enforced by default via rustls
    pub auth_profile: Option<String>, // Reference to env-var key name, never raw secret
    pub tags: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BehaviourFingerprint {
    pub fingerprint_id: String,
    pub endpoint_id: EndpointId,
    pub captured_at_ms: i64,
    pub status_distribution: BTreeMap<u16, u32>, // HTTP status -> sample count
    pub latency_p50_ms: u64,
    pub latency_p95_ms: u64,
    pub required_headers: Vec<String>,           // Lowercased header names
    pub content_type: Option<String>,
    pub error_shape_hash: Option<String>,        // SHA-256 of normalized 4xx/5xx body keys
    pub pagination_style: PaginationStyle,       // None | Cursor | Offset | LinkHeader
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaSnapshot {
    pub snapshot_id: SnapshotId,
    pub endpoint_id: EndpointId,
    pub captured_at_ms: i64,
    pub request_schema: Option<serde_json::Value>,
    pub response_schemas_by_status: BTreeMap<u16, serde_json::Value>, // Draft 2020-12 JSON Schema
    pub canonical_hash: String, // SHA-256 of canonicalized response_schemas_by_status
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DriftKind {
    SchemaFieldAdded,
    SchemaFieldRemoved,
    TypeChanged,
    NullabilityWidened,
    EnumNarrowed,
    StatusCodeChanged,
    HeaderRemoved,
    LatencyRegression,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftEvent {
    pub event_id: String,
    pub endpoint_id: EndpointId,
    pub baseline_snapshot_id: SnapshotId,
    pub current_snapshot_id: SnapshotId,
    pub drift_kind: DriftKind,
    pub json_pointer: String, // RFC 6901 pointer, e.g. "/data/amount_cents"
    pub old_value: Option<serde_json::Value>,
    pub new_value: Option<serde_json::Value>,
    pub detected_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatibilityVerdict {
    pub verdict_id: String,
    pub endpoint_id: EndpointId,
    pub overall_level: CompatibilityLevel, // Compatible | AdditiveOnly | BehaviouralWarning | Breaking
    pub score_0_to_100: u8,
    pub breaking_reasons: Vec<String>,
    pub affected_consumers: Vec<String>,
    pub recommended_action: RecommendedAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransformOp {
    RenameField { from_pointer: String, to_pointer: String },
    CastType { pointer: String, target_type: JsonPrimitive },
    CoalesceDefault { pointer: String, default_value: serde_json::Value },
    WrapArray { pointer: String },
    MapEnum { pointer: String, mapping: BTreeMap<String, String>, fallback: Option<String> },
    DropField { pointer: String },
    InjectHeader { name: String, value: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterSpec {
    pub adapter_id: AdapterId,
    pub endpoint_id: EndpointId,
    pub from_snapshot_id: SnapshotId,
    pub to_snapshot_id: SnapshotId,
    pub transform_ops: Vec<TransformOp>,
    pub rollback_safe: bool,
    pub validation_status: ValidationStatus, // Pending | Passed | Failed
    pub generated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub seq_no: u64,
    pub entry_id: String,
    pub timestamp_utc_ms: i64,
    pub actor: String,       // e.g. "arx-cli" | "arx-proxy"
    pub action: String,      // e.g. "DRIFT_DETECTED" | "ADAPTER_PROMOTED"
    pub resource_id: String,
    pub prev_hash: String,   // "GENESIS" for seq_no == 1
    pub entry_hash: String,  // SHA-256(seq_no || timestamp || action || resource_id || prev_hash || payload)
    pub payload: serde_json::Value,
}
```

- **[RECOMMENDATION]** Never store raw API credentials in `ApiEndpoint` or `AuditEntry`; store only environment variable key references (`auth_profile`) and redact `Authorization` / `Cookie` / `Set-Cookie` headers before fingerprinting or logging.

---

## 5. Dependency Graph Model (Consumer → Endpoint → Field Usage)

**[RECOMMENDATION]** Model API blast radius as a 3-tier directed graph linking **Consumers**, **Endpoints**, and **JSON Pointer Field Usages**.

```mermaid
flowchart LR
    C1["ConsumerNode: billing-worker (P0)"] -->|"ReadRequired: /data/items/*/total_cents"| E1["EndpointNode: GET /v1/orders/{id}"]
    C2["ConsumerNode: analytics-sync (P2)"] -->|"ReadOptional: /data/promo_code"| E1
    E1 -->|"DriftEvent: TypeChanged @ /data/items/*/total_cents"| V["ImpactScore: CRITICAL (BlockRelease / GenerateAdapter)"]
```

### 5.1 Graph Nodes & Edges

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyGraphNode {
    pub node_id: String,
    pub node_kind: GraphNodeKind, // Consumer { criticality: CriticalityTier } | Endpoint { endpoint_id }
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyGraphEdge {
    pub edge_id: String,
    pub consumer_id: String,
    pub endpoint_id: EndpointId,
    pub json_pointer: String,       // Supports '*' array wildcard, e.g. "/items/*/sku"
    pub access_mode: AccessMode,    // ReadRequired | ReadOptional | Write
    pub source_evidence: EvidenceSource, // ContractManifest | StaticAst | ProxyObserved
    pub last_seen_ms: i64,
}
```

### 5.2 Deterministic Impact Scoring Algorithm

1. **[RECOMMENDATION]** For each `DriftEvent`, match `DriftEvent.json_pointer` against `DependencyGraphEdge.json_pointer` using wildcard-aware RFC 6901 prefix matching (e.g., `/data/items/*/price` matches `/data/items/0/price` and `/data/items`).
2. **[RECOMMENDATION]** Weight each affected edge by `CriticalityTier` (`P0=4`, `P1=3`, `P2=2`, `P3=1`) × `AccessMode` (`ReadRequired=3`, `Write=3`, `ReadOptional=1`) × `DriftSeverity`.
3. **[RECOMMENDATION]** If a `SchemaFieldRemoved` or `TypeChanged` hits a `ReadRequired` edge on a `P0`/`P1` consumer, force `CompatibilityLevel::Breaking` and `RecommendedAction::GenerateAdapter` (or `BlockRelease` if no deterministic `TransformOp` can safely synthesize the missing data).
4. **[ASSUMPTION]** Initial field-usage edges are seeded from consumer contract manifests (e.g., JSON/YAML declarations) or static codebase scans, and enriched passively when `arx serve` is enabled.

---

## 6. Storage, Sandboxing & Integration Choices

### 6.1 SQLite (`rusqlite`) vs. Append-Only JSONL Audit Logs

**[RECOMMENDATION]** Use a **dual-persistence pattern** where each store has a distinct, non-overlapping responsibility:

| Concern | Mechanism | Rationale | Label |
| :--- | :--- | :--- | :--- |
| **Operational & Relational State** | `rusqlite` over SQLite `3.45.1` (`WAL` mode, `PRAGMA foreign_keys = ON`) | Fast indexed queries across endpoints, latest snapshots, drift history, dependency graph edges, and active adapters. Single `.db` file, zero server daemon required. | `RECOMMENDATION` |
| **Tamper-Evident Audit Trail** | Append-only JSONL (`audit/arx-audit-YYYY-MM-DD.jsonl`) | Hash-chained (`prev_hash` → `entry_hash`) immutable log opened with `O_APPEND` and flushed per write; trivially grep-able and exportable to SIEMs without locking SQLite. | `RECOMMENDATION` |
| **Large Schema / Golden Payloads** | Atomic file writes (write temp file in same dir + `fsync` + `rename`) | Keeps SQLite row sizes lean if large OpenAPI/JSON Schema blobs are archived on disk. | `RECOMMENDATION` |

#### Core SQLite DDL (Sketch)

```sql
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS endpoints (
    endpoint_id   TEXT PRIMARY KEY,
    service_name  TEXT NOT NULL,
    method        TEXT NOT NULL,
    path_template TEXT NOT NULL,
    base_url      TEXT NOT NULL,
    auth_profile  TEXT,
    created_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS schema_snapshots (
    snapshot_id    TEXT PRIMARY KEY,
    endpoint_id    TEXT NOT NULL REFERENCES endpoints(endpoint_id) ON DELETE CASCADE,
    captured_at_ms INTEGER NOT NULL,
    canonical_hash TEXT NOT NULL,
    payload_json   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_snapshots_endpoint_time
    ON schema_snapshots(endpoint_id, captured_at_ms DESC);

CREATE TABLE IF NOT EXISTS drift_events (
    event_id             TEXT PRIMARY KEY,
    endpoint_id          TEXT NOT NULL REFERENCES endpoints(endpoint_id) ON DELETE CASCADE,
    baseline_snapshot_id TEXT NOT NULL REFERENCES schema_snapshots(snapshot_id),
    current_snapshot_id  TEXT NOT NULL REFERENCES schema_snapshots(snapshot_id),
    drift_kind           TEXT NOT NULL,
    json_pointer         TEXT NOT NULL,
    detected_at_ms       INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_drift_endpoint_time
    ON drift_events(endpoint_id, detected_at_ms DESC);

CREATE TABLE IF NOT EXISTS field_usages (
    edge_id         TEXT PRIMARY KEY,
    consumer_id     TEXT NOT NULL,
    endpoint_id     TEXT NOT NULL REFERENCES endpoints(endpoint_id) ON DELETE CASCADE,
    json_pointer    TEXT NOT NULL,
    access_mode     TEXT NOT NULL,
    source_evidence TEXT NOT NULL,
    last_seen_ms    INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_field_usages_endpoint
    ON field_usages(endpoint_id);
```

### 6.2 Sandboxed Adapter Execution Strategy

| Tier | Mechanism | Security & Performance Profile | Use Case | Label |
| :--- | :--- | :--- | :--- | :--- |
| **Tier 1 (Default)** | Deterministic Transform DSL / AST (`Vec<TransformOp>` evaluated in-process over `serde_json::Value`) | **Zero arbitrary code execution**, bounded op count & recursion depth, sub-millisecond latency, statically inspectable. | 95%+ of API drift (field renames, type casts, enum maps, defaults, header injection). | `RECOMMENDATION` |
| **Tier 2 (Optional)** | `bwrap` (`bubblewrap 0.9.0`, verified installed) or `wasmtime` (via Cargo feature) | OS namespace isolation (`--unshare-all --ro-bind /usr /usr --die-with-parent`, no network/FS write) or WASI fuel-metered sandbox. | Complex custom transforms that cannot be expressed in `TransformOp`. | `RECOMMENDATION` |

### 6.3 Integration Modes (CLI + Optional Local Proxy)

1. **[RECOMMENDATION]** **CLI / CI Gate (`arx`)**:
   - `arx probe --endpoint <id>` — executes bounded async probes (`tokio::sync::Semaphore`, per-request `timeout`, jittered exponential backoff), infers schema, stores snapshot + fingerprint.
   - `arx diff --endpoint <id>` — compares latest vs. baseline snapshot, scores compatibility + dependency impact, exits `0` (safe), `2` (breaking drift), or `3` (error).
   - `arx adapt --endpoint <id>` — synthesizes a `TransformOp` `AdapterSpec` for reversible drifts (e.g., `RenameField`, `CastType`, `CoalesceDefault`) and validates it against golden samples.
2. **[RECOMMENDATION]** **Local Resilient Proxy (`arx serve --listen 127.0.0.1:8080`)**:
   - Built with `axum` + `hyper` + `rustls` inside `arx-cli`.
   - Routes local consumer traffic to upstream APIs, applies `ValidationStatus::Passed` `AdapterSpec`s inline on responses/requests, records observed JSON paths into `field_usages`, and trips a circuit breaker (returning a structured `502` or cached fallback) if an unadapted `Breaking` drift is detected.

---

## 7. Assumptions, Unknowns & Blockers

- **[ASSUMPTION]** Target APIs primarily exchange UTF-8 JSON payloads over HTTP/1.1 or HTTP/2 with TLS 1.2/1.3. Non-JSON binary protocols (e.g., gRPC/Protobuf wire streams) are out of scope for Phase 1 schema inference unless `.proto` descriptors are explicitly supplied.
- **[ASSUMPTION]** Schema inference from a single HTTP response cannot reliably distinguish `required` vs. `optional` fields; `arx-probe` should aggregate `N >= 3` samples (or merge with an explicit OpenAPI/JSON Schema baseline) before marking a field `required`.
- **[UNKNOWN]** Whether target upstreams enforce strict rate limits or WAF rules that could flag synthetic `arx probe` traffic; configurable rate limits (`--rps`) and `User-Agent` headers are required.
- **[BLOCKER — Conditional]** Enabling `wasmtime` for Tier-2 WASM adapters requires downloading and compiling the `wasmtime` crate family via `crates.io` (`wasmtime` CLI is not pre-installed locally per `TESTED RESULT` in Phase 0). Tier-1 AST transforms and `bwrap 0.9.0` have **zero** blockers.
