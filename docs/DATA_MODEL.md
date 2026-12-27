# Data Model & Persistence — APIResilience-X

## 1. Core Domain Types (`crates/arx-core/src/models.rs`)

- **Identifiers:** Newtypes `EndpointId(String)`, `SnapshotId(String)`, `AdapterId(String)`.
- **Endpoint & Fingerprinting:** `ApiEndpoint`, `HttpMethod`, `PaginationStyle`, `BehaviourFingerprint`, `SchemaSnapshot`.
- **Drift & Compatibility (`DEC-003`, `DEC-004`):**
  - `DriftKind`: `SchemaFieldAdded`, `SchemaFieldRemoved`, `FieldRenamed`, `TypeChanged`, `NullabilityWidened`, `EnumChanged`, `EnvelopeChanged`, `StatusCodeChanged`, `HeaderChanged`, `LatencyRegression`.
  - `CompatibilityClass`: `NonBreaking`, `SoftBreaking`, `Ambiguous`, `HardBreaking`.
  - `ImpactTier`: `P3Low` (`0..=24`), `P2Medium` (`25..=49`), `P1High` (`50..=79`), `P0Critical` (`80..=100`).
  - `CompatibilityVerdict`: Aggregates classification, weakest-link confidence, impact score/tier, breaking reasons, affected consumers, and `RecommendedAction`.
- **Dependency Graph:** `DependencyGraphNode` (`Consumer` with `CriticalityTier` `P0..P3` or `Endpoint`) and `DependencyGraphEdge` (RFC 6901 JSON Pointer, `AccessMode`, `EvidenceSource`).
- **Adapters (`DEC-005`):** `AdapterSpec` containing `Vec<TransformOp>` (`MapStatus`, `UnwrapEnvelope`, `WrapEnvelope`, `RenameField`, `CoerceChecked`, `InjectDefault`), `artifact_sha256`, and `ValidationStatus`.

## 2. SQLite Schema (`crates/arx-store/src/migrations.rs`, V1)

Configured with `PRAGMA foreign_keys = ON;`, `PRAGMA busy_timeout = 5000;`, and `PRAGMA journal_mode = WAL;` (for file-backed databases).

| Table | Primary Key | Foreign Keys & Indexes | Purpose |
| :--- | :--- | :--- | :--- |
| `schema_migrations` | `version` | — | Tracks idempotent applied schema versions |
| `endpoints` | `endpoint_id` | — | Registered upstream API endpoints |
| `schema_snapshots` | `snapshot_id` | `endpoint_id` → `endpoints`; `idx_snapshots_endpoint_time` | Captured Draft 2020-12 schema snapshots |
| `drift_events` | `event_id` | `endpoint_id`, `baseline_snapshot_id`, `current_snapshot_id`; `idx_drift_endpoint_time` | Detected drift events |
| `field_usages` | `edge_id` | `endpoint_id` → `endpoints`; `idx_field_usages_endpoint` | Consumer-to-endpoint field dependency edges |
| `adapter_versions` | `adapter_id` | `endpoint_id`, `from_snapshot_id`, `to_snapshot_id`; `idx_adapters_endpoint_active` | Hash-pinned adapter specifications & active pointer |
| `audit_log` | `seq_no` (`AUTOINCREMENT`) | `entry_id` (`UNIQUE`) | SQLite mirror for structured audit records |

## 3. Append-Only JSONL Audit Log (`crates/arx-store/src/audit.rs`)

Each line in `audit/arx-audit.jsonl` is an `AuditEntry` with `prev_hash` chaining to the prior entry's `entry_hash` (`SHA-256(seq_no|timestamp|actor|action|resource_id|prev_hash|payload)`), `fsync`ed on every append, with automatic secret redaction via `redact_json_secrets`.
