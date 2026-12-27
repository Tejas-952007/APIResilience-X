//! Idempotent SQLite schema migrations.

use rusqlite::{Connection, TransactionBehavior};

use arx_core::{ArxError, ArxResult};

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_schema",
        sql: r#"
CREATE TABLE IF NOT EXISTS endpoints (
    endpoint_id   TEXT PRIMARY KEY,
    service_name  TEXT NOT NULL,
    method        TEXT NOT NULL,
    path_template TEXT NOT NULL,
    base_url      TEXT NOT NULL,
    auth_profile  TEXT,
    tags_json     TEXT NOT NULL DEFAULT '{}',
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
    payload_json         TEXT NOT NULL,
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

CREATE TABLE IF NOT EXISTS adapter_versions (
    adapter_id        TEXT PRIMARY KEY,
    endpoint_id       TEXT NOT NULL REFERENCES endpoints(endpoint_id) ON DELETE CASCADE,
    from_snapshot_id  TEXT NOT NULL REFERENCES schema_snapshots(snapshot_id),
    to_snapshot_id    TEXT NOT NULL REFERENCES schema_snapshots(snapshot_id),
    transform_json    TEXT NOT NULL,
    artifact_sha256   TEXT NOT NULL,
    validation_status TEXT NOT NULL,
    is_active         INTEGER NOT NULL DEFAULT 0,
    generated_at_ms   INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_adapters_endpoint_active
    ON adapter_versions(endpoint_id, is_active);

CREATE TABLE IF NOT EXISTS audit_log (
    seq_no           INTEGER PRIMARY KEY AUTOINCREMENT,
    entry_id         TEXT NOT NULL UNIQUE,
    timestamp_utc_ms INTEGER NOT NULL,
    actor            TEXT NOT NULL,
    action           TEXT NOT NULL,
    resource_id      TEXT NOT NULL,
    prev_hash        TEXT NOT NULL,
    entry_hash       TEXT NOT NULL,
    payload_json     TEXT NOT NULL
);
"#,
    },
    Migration {
        version: 2,
        name: "observations_table",
        sql: r#"
CREATE TABLE IF NOT EXISTS observations (
    observation_id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL,
    endpoint_id    TEXT NOT NULL REFERENCES endpoints(endpoint_id) ON DELETE CASCADE,
    service_name   TEXT NOT NULL,
    method         TEXT NOT NULL,
    status_code    INTEGER,
    content_type   TEXT,
    latency_ms     INTEGER NOT NULL,
    observed_at_ms INTEGER NOT NULL,
    outcome        TEXT NOT NULL,
    error_class    TEXT,
    payload_json   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_observations_endpoint_time
    ON observations(endpoint_id, observed_at_ms DESC);
"#,
    },
    Migration {
        version: 3,
        name: "behaviour_fingerprints_table",
        sql: r#"
CREATE TABLE IF NOT EXISTS behaviour_fingerprints (
    fingerprint_id TEXT PRIMARY KEY,
    endpoint_id    TEXT NOT NULL REFERENCES endpoints(endpoint_id) ON DELETE CASCADE,
    captured_at_ms INTEGER NOT NULL,
    sample_count   INTEGER NOT NULL,
    latency_p50_ms INTEGER NOT NULL,
    latency_p95_ms INTEGER NOT NULL,
    latency_p99_ms INTEGER NOT NULL,
    payload_json   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_fingerprints_endpoint_time
    ON behaviour_fingerprints(endpoint_id, captured_at_ms DESC);
"#,
    },
    Migration {
        version: 4,
        name: "adapter_lifecycle_and_regression_tables",
        sql: r#"
CREATE TABLE IF NOT EXISTS adapter_proposals (
    adapter_id           TEXT PRIMARY KEY,
    endpoint_id          TEXT NOT NULL REFERENCES endpoints(endpoint_id) ON DELETE CASCADE,
    version              INTEGER NOT NULL,
    safety_class         TEXT NOT NULL,
    lifecycle_state      TEXT NOT NULL,
    artifact_sha256      TEXT NOT NULL,
    previous_adapter_id  TEXT,
    payload_json         TEXT NOT NULL,
    generated_at_ms      INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_adapter_proposals_endpoint_ver
    ON adapter_proposals(endpoint_id, version DESC);

CREATE TABLE IF NOT EXISTS adapter_validations (
    validation_id TEXT PRIMARY KEY,
    adapter_id    TEXT NOT NULL REFERENCES adapter_proposals(adapter_id) ON DELETE CASCADE,
    passed        INTEGER NOT NULL,
    total_cases   INTEGER NOT NULL,
    passed_cases  INTEGER NOT NULL,
    failed_cases  INTEGER NOT NULL,
    report_json   TEXT NOT NULL,
    executed_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_adapter_validations_adapter
    ON adapter_validations(adapter_id, executed_at_ms DESC);

CREATE TABLE IF NOT EXISTS adapter_state_history (
    seq_id        INTEGER PRIMARY KEY AUTOINCREMENT,
    adapter_id    TEXT NOT NULL REFERENCES adapter_proposals(adapter_id) ON DELETE CASCADE,
    endpoint_id   TEXT NOT NULL REFERENCES endpoints(endpoint_id) ON DELETE CASCADE,
    from_state    TEXT,
    to_state      TEXT NOT NULL,
    actor         TEXT NOT NULL,
    note          TEXT,
    changed_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_adapter_history_endpoint
    ON adapter_state_history(endpoint_id, seq_id DESC);
"#,
    },
    Migration {
        version: 5,
        name: "adapter_regressions_bound_table",
        sql: r#"
CREATE TABLE IF NOT EXISTS adapter_regressions (
    validation_id          TEXT PRIMARY KEY,
    adapter_id             TEXT NOT NULL REFERENCES adapter_proposals(adapter_id) ON DELETE CASCADE,
    version                INTEGER NOT NULL,
    artifact_sha256        TEXT NOT NULL,
    consumer_schema_ref    TEXT NOT NULL,
    baseline_fixture_count INTEGER NOT NULL,
    passed                 INTEGER NOT NULL,
    report_json            TEXT NOT NULL,
    executed_at_ms         INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_adapter_regressions_lookup
    ON adapter_regressions(adapter_id, version, artifact_sha256, passed);
"#,
    },
    Migration {
        version: 6,
        name: "dependency_graph_and_impact_runs",
        sql: r#"
CREATE TABLE IF NOT EXISTS dependency_nodes (
    node_id       TEXT PRIMARY KEY,
    kind          TEXT NOT NULL,
    name          TEXT NOT NULL,
    criticality   TEXT NOT NULL,
    endpoint_id   TEXT REFERENCES endpoints(endpoint_id) ON DELETE SET NULL,
    payload_json  TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_dep_nodes_endpoint
    ON dependency_nodes(endpoint_id);

CREATE TABLE IF NOT EXISTS dependency_edges (
    edge_id           TEXT PRIMARY KEY,
    from_node_id      TEXT NOT NULL REFERENCES dependency_nodes(node_id) ON DELETE CASCADE,
    to_node_id        TEXT NOT NULL REFERENCES dependency_nodes(node_id) ON DELETE CASCADE,
    relation          TEXT NOT NULL,
    field_pointer     TEXT,
    evidence_kind     TEXT NOT NULL,
    confidence        REAL NOT NULL,
    first_observed_ms INTEGER NOT NULL,
    last_observed_ms  INTEGER NOT NULL,
    payload_json      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_dep_edges_from ON dependency_edges(from_node_id);
CREATE INDEX IF NOT EXISTS idx_dep_edges_to   ON dependency_edges(to_node_id);

CREATE TABLE IF NOT EXISTS impact_runs (
    run_id               TEXT PRIMARY KEY,
    endpoint_id          TEXT NOT NULL REFERENCES endpoints(endpoint_id) ON DELETE CASCADE,
    drift_report_id      TEXT NOT NULL,
    analyzed_at_ms       INTEGER NOT NULL,
    overall_impact_score INTEGER NOT NULL,
    overall_tier         TEXT NOT NULL,
    blast_radius_count   INTEGER NOT NULL,
    payload_json         TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_impact_runs_endpoint_time
    ON impact_runs(endpoint_id, analyzed_at_ms DESC);

CREATE TABLE IF NOT EXISTS impact_findings (
    finding_id            TEXT PRIMARY KEY,
    run_id                TEXT NOT NULL REFERENCES impact_runs(run_id) ON DELETE CASCADE,
    node_id               TEXT NOT NULL,
    is_direct             INTEGER NOT NULL,
    hop_distance          INTEGER NOT NULL,
    raw_impact_score      REAL NOT NULL,
    residual_impact_score REAL NOT NULL,
    protection_status     TEXT NOT NULL,
    payload_json          TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_impact_findings_run ON impact_findings(run_id);
"#,
    },
    Migration {
        version: 7,
        name: "dependency_edge_uniqueness_snapshots_and_outbox",
        sql: r#"
CREATE UNIQUE INDEX IF NOT EXISTS idx_dep_edges_logical_unique
    ON dependency_edges(from_node_id, to_node_id, relation, COALESCE(field_pointer, ''));

CREATE TABLE IF NOT EXISTS impact_run_snapshots (
    run_id            TEXT PRIMARY KEY REFERENCES impact_runs(run_id) ON DELETE CASCADE,
    algorithm_version TEXT NOT NULL,
    snapshot_sha256   TEXT NOT NULL,
    snapshot_json     TEXT NOT NULL,
    created_at_ms     INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_outbox (
    outbox_id       TEXT PRIMARY KEY,
    actor           TEXT NOT NULL,
    action          TEXT NOT NULL,
    resource_id     TEXT NOT NULL,
    payload_json    TEXT NOT NULL,
    status          TEXT NOT NULL,
    attempts        INTEGER NOT NULL DEFAULT 0,
    last_error      TEXT,
    created_at_ms   INTEGER NOT NULL,
    delivered_at_ms INTEGER
);
CREATE INDEX IF NOT EXISTS idx_audit_outbox_status
    ON audit_outbox(status, created_at_ms ASC);
"#,
    },
    Migration {
        version: 8,
        name: "audit_outbox_claiming_and_dead_letter",
        sql: r#"
ALTER TABLE audit_outbox ADD COLUMN claimed_at_ms INTEGER;
ALTER TABLE audit_outbox ADD COLUMN dead_lettered_at_ms INTEGER;
"#,
    },
];

/// Apply all pending SQLite migrations idempotently inside transactions.
pub fn run_migrations(conn: &mut Connection, now_ms: i64) -> ArxResult<usize> {
    let mut applied_count = 0;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| ArxError::Migration(format!("failed to start migration tx: {e}")))?;

    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version       INTEGER PRIMARY KEY,
            name          TEXT NOT NULL,
            applied_at_ms INTEGER NOT NULL
        );",
    )
    .map_err(|e| ArxError::Migration(format!("failed to create schema_migrations: {e}")))?;

    for migration in MIGRATIONS {
        let already_applied: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
                [migration.version],
                |row| row.get(0),
            )
            .map_err(|e| ArxError::Migration(format!("migration check failed: {e}")))?;

        if already_applied {
            continue;
        }

        tx.execute_batch(migration.sql).map_err(|e| {
            ArxError::Migration(format!("migration V{} failed: {e}", migration.version))
        })?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, applied_at_ms) VALUES (?1, ?2, ?3)",
            rusqlite::params![migration.version, migration.name, now_ms],
        )
        .map_err(|e| {
            ArxError::Migration(format!(
                "failed to record migration V{}: {e}",
                migration.version
            ))
        })?;
        applied_count += 1;
    }

    tx.commit()
        .map_err(|e| ArxError::Migration(format!("failed to commit migrations: {e}")))?;

    Ok(applied_count)
}
