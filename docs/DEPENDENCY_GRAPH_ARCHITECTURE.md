# Dependency Graph Architecture — APIResilience-X (Phase 5)

## 1. Entity & Relationship Model (`crates/arx-core/src/models.rs`)

- **Entity Kinds (`DependencyEntityKind`):** `EXTERNAL_ENDPOINT`, `API_OPERATION`, `JSON_FIELD_PATH`, `APP_COMPONENT`, `SERVICE_MODULE`, `WORKFLOW`, `CONSUMER`, `ADAPTER_VERSION`.
- **Relationships (`DependencyRelation`):** `CONSUMES`, `READS_FIELD`, `WRITES_FIELD`, `DEPENDS_ON`, `CALLS`, `TRANSFORMS`, `PROTECTED_BY_ADAPTER`.

## 2. SQLite V6 Persistence (`crates/arx-store/src/migrations.rs`, `sqlite.rs`)

- `dependency_nodes`: Stable `node_id` PK, `kind`, `name`, `criticality` (`P0..P3`), optional `endpoint_id` FK (`ON DELETE SET NULL`), bounded at `MAX_GRAPH_NODES = 10_000`.
- `dependency_edges`: Stable `edge_id` PK, `from_node_id`/`to_node_id` FKs (`ON DELETE CASCADE`), `relation`, `field_pointer`, `evidence_kind`, `confidence`, `first_observed_ms`, `last_observed_ms`, bounded at `MAX_GRAPH_EDGES = 50_000` with self-loop rejection.
- `impact_runs` & `impact_findings`: Transactional historical impact run records.
