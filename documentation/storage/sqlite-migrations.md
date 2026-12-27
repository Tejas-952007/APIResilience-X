# H1. SQLite Schema & Migrations V1–V8 (`arx-store`)

APIResilience-X uses embedded SQLite (`rusqlite` with `bundled` feature) configured with Write-Ahead Logging (`WAL`), `busy_timeout`, and `PRAGMA foreign_keys = ON`.

**Source Files:** `crates/arx-store/src/migrations.rs`, `crates/arx-store/src/sqlite.rs`.

---

## 1. Migration Strategy (V1–V8)

Migrations are forward-only, idempotent, and protected by `BEGIN IMMEDIATE` transaction locking (`AUD-6.5-02`). After acquiring the write lock, `SqliteStore::migrate` re-checks `schema_migrations` so concurrent `arx migrate` and `arx serve` processes never race on initialization.

| Version | Tables Added / Altered | Purpose |
| --- | --- | --- |
| **V1** | `endpoints`, `schema_snapshots`, `drift_events`, `field_usages`, `adapter_versions`, `audit_log` | Core domain tables |
| **V2** | `observations` | Live HTTP observation storage with status, latency, redacted headers & JSON |
| **V3** | `behaviour_fingerprints` | Statistical behavioural baselines |
| **V4** | `adapter_proposals`, `adapter_validations`, `adapter_state_history`, `adapter_regressions` | Adapter synthesis & lifecycle governance |
| **V5** | `adapter_regressions` (`schema_sha256`, `artifact_sha256`) | Binds regression results to exact artifact & schema digests |
| **V6** | `dependency_nodes`, `dependency_edges`, `impact_runs`, `impact_findings` | Persistent dependency graph & impact analysis |
| **V7** | `dependency_edges` provenance/uniqueness, `impact_run_snapshots`, `audit_outbox` | Evidence provenance, immutable snapshots, transactional outbox |
| **V8** | `audit_outbox` (`_outbox_id`, `status`, `attempts`, `last_error`, `claimed_at_ms`) | Idempotent cross-process outbox state machine (`PENDING`, `IN_FLIGHT`, `DELIVERED`, `DEAD_LETTER`) |

---

## 2. Transaction Boundaries & Concurrency

- **Atomic Mutations:** Lifecycle transitions (`approve`, `activate`, `reject`, `rollback`) and impact runs commit business rows, history records, and `audit_outbox` intents inside the same SQLite transaction.
- **UUID v4 Run IDs:** `impact_runs.run_id` uses OS CSPRNG UUID v4 identifiers (`Phase 5.8`), preventing multi-process sequence collisions.
