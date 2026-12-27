//! SQLite-backed [`StateStore`] implementation using `rusqlite`.

use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};
use sha2::{Digest, Sha256};

use arx_core::{
    new_uuid_v4, AccessMode, AdapterHistoryEntry, AdapterId, AdapterLifecycleState,
    AdapterProposal, AdapterSpec, ApiEndpoint, ApiObservation, ArxError, ArxResult,
    AuditEntryInput, AuditSink, BehaviourFingerprint, Clock, DependencyEdge,
    DependencyEvidenceKind, DependencyGraphEdge, DependencyNode, DriftEvent, EndpointId,
    EvidenceSource, HttpMethod, ImpactAnalysisRun, ImpactRunSnapshot, RegressionReport,
    SchemaSnapshot, StateStore, SystemClock, ValidationStatus,
};

use crate::migrations::run_migrations;

/// Thread-safe SQLite store for APIResilience-X operational state.
pub struct SqliteStore {
    conn: Mutex<Connection>,
}

impl SqliteStore {
    /// Open (or create) a SQLite database at `path` and configure WAL + foreign keys.
    pub fn open(path: &Path) -> ArxResult<Self> {
        let is_memory = path == Path::new(":memory:");
        if !is_memory {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| {
                        ArxError::Storage(format!("failed to create db directory: {e}"))
                    })?;
                }
            }
        }

        let conn = if is_memory {
            Connection::open_in_memory()
        } else {
            Connection::open(path)
        }
        .map_err(|e| ArxError::Storage(format!("failed to open sqlite db: {e}")))?;

        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|e| ArxError::Storage(format!("failed to configure sqlite pragmas: {e}")))?;

        if !is_memory {
            let mode: String = conn
                .query_row("PRAGMA journal_mode;", [], |r| r.get(0))
                .unwrap_or_default();
            if !mode.eq_ignore_ascii_case("wal") {
                conn.execute_batch("PRAGMA journal_mode = WAL;")
                    .map_err(|e| ArxError::Storage(format!("failed to enable WAL mode: {e}")))?;
            }
        }

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Run pending schema migrations idempotently, returning the count applied.
    pub fn migrate(&self) -> ArxResult<usize> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        run_migrations(&mut conn, SystemClock.now_utc_ms())
    }

    /// Verify database connectivity and migration table presence.
    pub fn health_check(&self) -> ArxResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let val: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .map_err(|e| ArxError::Storage(format!("sqlite health check failed: {e}")))?;
        if val < 1 {
            return Err(ArxError::Storage(
                "schema_migrations has no applied versions".to_string(),
            ));
        }
        Ok(())
    }

    /// Upsert an [`ApiEndpoint`] record.
    pub fn upsert_endpoint(&self, endpoint: &ApiEndpoint, now_ms: i64) -> ArxResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let method = serde_json::to_string(&endpoint.method)
            .map_err(|e| ArxError::Internal(e.to_string()))?;
        let tags_json =
            serde_json::to_string(&endpoint.tags).map_err(|e| ArxError::Internal(e.to_string()))?;
        conn.execute(
            "INSERT INTO endpoints (endpoint_id, service_name, method, path_template, base_url, auth_profile, tags_json, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(endpoint_id) DO UPDATE SET
                service_name = excluded.service_name,
                method = excluded.method,
                path_template = excluded.path_template,
                base_url = excluded.base_url,
                auth_profile = excluded.auth_profile,
                tags_json = excluded.tags_json",
            rusqlite::params![
                endpoint.endpoint_id.0,
                endpoint.service_name,
                method.trim_matches('"'),
                endpoint.path_template,
                endpoint.base_url,
                endpoint.auth_profile,
                tags_json,
                now_ms,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to upsert endpoint: {e}")))?;
        Ok(())
    }

    /// Return the next monotonic adapter version for `endpoint_id`.
    pub fn next_adapter_version(&self, endpoint_id: &EndpointId) -> ArxResult<u32> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let max_ver: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM adapter_proposals WHERE endpoint_id = ?1",
                [&endpoint_id.0],
                |r| r.get(0),
            )
            .map_err(|e| ArxError::Storage(format!("failed to query adapter version: {e}")))?;
        Ok((max_ver + 1) as u32)
    }

    /// Persist a new [`AdapterProposal`] and record initial `PROPOSED` history.
    pub fn save_adapter_proposal(
        &self,
        proposal: &AdapterProposal,
        actor: &str,
        note: Option<&str>,
        now_ms: i64,
    ) -> ArxResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| ArxError::Storage(format!("failed to start proposal tx: {e}")))?;

        let safety = serde_json::to_string(&proposal.safety_class)
            .map_err(|e| ArxError::Internal(e.to_string()))?;
        let state = serde_json::to_string(&proposal.lifecycle_state)
            .map_err(|e| ArxError::Internal(e.to_string()))?;
        let payload_json =
            serde_json::to_string(proposal).map_err(|e| ArxError::Internal(e.to_string()))?;

        tx.execute(
            "INSERT INTO adapter_proposals (
                adapter_id, endpoint_id, version, safety_class, lifecycle_state,
                artifact_sha256, previous_adapter_id, payload_json, generated_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                proposal.spec.adapter_id.0,
                proposal.spec.endpoint_id.0,
                proposal.version as i64,
                safety.trim_matches('"'),
                state.trim_matches('"'),
                proposal.spec.artifact_sha256,
                proposal.previous_adapter_id.as_ref().map(|a| a.0.as_str()),
                payload_json,
                proposal.spec.generated_at_ms,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to insert adapter proposal: {e}")))?;

        tx.execute(
            "INSERT INTO adapter_state_history (adapter_id, endpoint_id, from_state, to_state, actor, note, changed_at_ms)
             VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                proposal.spec.adapter_id.0,
                proposal.spec.endpoint_id.0,
                state.trim_matches('"'),
                actor,
                note,
                now_ms,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to record adapter history: {e}")))?;

        tx.commit()
            .map_err(|e| ArxError::Storage(format!("failed to commit proposal tx: {e}")))?;
        Ok(())
    }

    /// Retrieve an [`AdapterProposal`] by ID.
    pub fn get_adapter_proposal(
        &self,
        adapter_id: &AdapterId,
    ) -> ArxResult<Option<AdapterProposal>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let raw_opt: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM adapter_proposals WHERE adapter_id = ?1",
                [&adapter_id.0],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query adapter proposal: {e}")))?;

        match raw_opt {
            Some(raw) => serde_json::from_str(&raw)
                .map(Some)
                .map_err(|e| ArxError::Storage(format!("corrupt adapter proposal json: {e}"))),
            None => Ok(None),
        }
    }

    /// List all registered [`ApiEndpoint`]s ordered by `endpoint_id`.
    pub fn list_endpoints(&self) -> ArxResult<Vec<ApiEndpoint>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT endpoint_id, service_name, method, path_template, base_url, auth_profile, tags_json
                 FROM endpoints ORDER BY endpoint_id ASC",
            )
            .map_err(|e| ArxError::Storage(format!("failed to prepare list_endpoints: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, String>(6)?,
                ))
            })
            .map_err(|e| ArxError::Storage(format!("failed to query endpoints: {e}")))?;
        let mut out = Vec::new();
        for r in rows {
            let (id, service_name, method_str, path_template, base_url, auth_profile, tags_json) =
                r.map_err(|e| ArxError::Storage(e.to_string()))?;
            let method: HttpMethod = serde_json::from_str(&format!("\"{method_str}\""))
                .map_err(|e| ArxError::Storage(format!("invalid method '{method_str}': {e}")))?;
            let tags = serde_json::from_str(&tags_json)
                .map_err(|e| ArxError::Storage(format!("corrupt tags_json: {e}")))?;
            out.push(ApiEndpoint {
                endpoint_id: EndpointId(id),
                service_name,
                method,
                path_template,
                base_url,
                auth_profile,
                tags,
            });
        }
        Ok(out)
    }

    /// List [`AdapterProposal`]s (optionally filtered by `endpoint_id`), newest first.
    pub fn list_adapter_proposals(
        &self,
        endpoint_id: Option<&EndpointId>,
        limit: usize,
    ) -> ArxResult<Vec<AdapterProposal>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let clamped = limit.min(200) as i64;
        let mut out = Vec::new();
        if let Some(ep) = endpoint_id {
            let mut stmt = conn
                .prepare(
                    "SELECT payload_json FROM adapter_proposals
                     WHERE endpoint_id = ?1
                     ORDER BY version DESC, generated_at_ms DESC
                     LIMIT ?2",
                )
                .map_err(|e| {
                    ArxError::Storage(format!("failed to prepare list_adapter_proposals: {e}"))
                })?;
            let rows = stmt
                .query_map(rusqlite::params![&ep.0, clamped], |r| r.get::<_, String>(0))
                .map_err(|e| ArxError::Storage(format!("failed to query proposals: {e}")))?;
            for r in rows {
                let raw = r.map_err(|e| ArxError::Storage(e.to_string()))?;
                out.push(
                    serde_json::from_str(&raw)
                        .map_err(|e| ArxError::Storage(format!("corrupt proposal json: {e}")))?,
                );
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT payload_json FROM adapter_proposals
                     ORDER BY generated_at_ms DESC, version DESC
                     LIMIT ?1",
                )
                .map_err(|e| {
                    ArxError::Storage(format!("failed to prepare list_adapter_proposals: {e}"))
                })?;
            let rows = stmt
                .query_map([clamped], |r| r.get::<_, String>(0))
                .map_err(|e| ArxError::Storage(format!("failed to query proposals: {e}")))?;
            for r in rows {
                let raw = r.map_err(|e| ArxError::Storage(e.to_string()))?;
                out.push(
                    serde_json::from_str(&raw)
                        .map_err(|e| ArxError::Storage(format!("corrupt proposal json: {e}")))?,
                );
            }
        }
        Ok(out)
    }

    /// List [`RegressionReport`]s for a given [`AdapterId`], newest first.
    pub fn list_regression_reports(
        &self,
        adapter_id: &AdapterId,
    ) -> ArxResult<Vec<RegressionReport>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT report_json FROM adapter_regressions
                 WHERE adapter_id = ?1
                 ORDER BY executed_at_ms DESC",
            )
            .map_err(|e| {
                ArxError::Storage(format!("failed to prepare list_regression_reports: {e}"))
            })?;
        let rows = stmt
            .query_map([&adapter_id.0], |r| r.get::<_, String>(0))
            .map_err(|e| ArxError::Storage(format!("failed to query regressions: {e}")))?;
        let mut out = Vec::new();
        for r in rows {
            let raw = r.map_err(|e| ArxError::Storage(e.to_string()))?;
            out.push(
                serde_json::from_str(&raw)
                    .map_err(|e| ArxError::Storage(format!("corrupt regression json: {e}")))?,
            );
        }
        Ok(out)
    }

    /// Retrieve the currently `ACTIVE` adapter for an endpoint, if any.
    pub fn active_adapter_for_endpoint(
        &self,
        endpoint_id: &EndpointId,
    ) -> ArxResult<Option<AdapterProposal>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let raw_opt: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM adapter_proposals
                 WHERE endpoint_id = ?1 AND lifecycle_state = 'ACTIVE'
                 ORDER BY version DESC LIMIT 1",
                [&endpoint_id.0],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query active adapter: {e}")))?;

        match raw_opt {
            Some(raw) => serde_json::from_str(&raw)
                .map(Some)
                .map_err(|e| ArxError::Storage(format!("corrupt active adapter json: {e}"))),
            None => Ok(None),
        }
    }

    /// Persist a [`RegressionReport`] in `adapter_regressions`.
    pub fn save_regression_report(&self, report: &RegressionReport) -> ArxResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let report_json =
            serde_json::to_string(report).map_err(|e| ArxError::Internal(e.to_string()))?;
        let val_id = format!(
            "val-{}-v{}-{}",
            report.adapter_id.0, report.version, report.executed_at_ms
        );
        conn.execute(
            "INSERT INTO adapter_regressions (
                validation_id, adapter_id, version, artifact_sha256,
                consumer_schema_ref, baseline_fixture_count, passed,
                report_json, executed_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                val_id,
                report.adapter_id.0,
                report.version as i64,
                report.artifact_sha256,
                report.consumer_schema_ref,
                report.baseline_fixture_count as i64,
                i64::from(report.passed),
                report_json,
                report.executed_at_ms,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to save regression report: {e}")))?;
        Ok(())
    }

    /// Independently verify that the currently `ACTIVE` adapter for `endpoint_id`
    /// passes SHA-256 integrity, validation, approval, and regression binding.
    pub fn verify_active_adapter_ready(
        &self,
        endpoint_id: &EndpointId,
    ) -> ArxResult<AdapterProposal> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let raw_opt: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM adapter_proposals
                 WHERE endpoint_id = ?1 AND lifecycle_state = 'ACTIVE'
                 ORDER BY version DESC LIMIT 1",
                [&endpoint_id.0],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query active adapter: {e}")))?;

        let raw = raw_opt.ok_or_else(|| {
            ArxError::NotFound(format!(
                "no active adapter for endpoint '{}'",
                endpoint_id.0
            ))
        })?;
        let proposal: AdapterProposal = serde_json::from_str(&raw)
            .map_err(|e| ArxError::Storage(format!("corrupt active adapter json: {e}")))?;

        if proposal.lifecycle_state != AdapterLifecycleState::Active {
            return Err(ArxError::AdapterRejected(
                "adapter is not in ACTIVE lifecycle state".to_string(),
            ));
        }
        if proposal.spec.validation_status != ValidationStatus::Passed {
            return Err(ArxError::AdapterRejected(
                "active adapter does not have Passed validation status".to_string(),
            ));
        }
        if proposal.approval_actor.is_none() {
            return Err(ArxError::AdapterRejected(
                "active adapter is missing explicit approval_actor".to_string(),
            ));
        }
        let recomputed = compute_ops_sha256_store(&proposal.spec.transform_ops)?;
        if recomputed != proposal.spec.artifact_sha256 {
            return Err(ArxError::AdapterRejected(format!(
                "active adapter SHA-256 mismatch: expected {recomputed}, got {}",
                proposal.spec.artifact_sha256
            )));
        }
        let has_passed_reg: bool = conn
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM adapter_regressions
                    WHERE adapter_id = ?1 AND version = ?2 AND artifact_sha256 = ?3 AND passed = 1
                )",
                rusqlite::params![
                    proposal.spec.adapter_id.0,
                    proposal.version as i64,
                    proposal.spec.artifact_sha256,
                ],
                |r| r.get(0),
            )
            .map_err(|e| ArxError::Storage(format!("failed to verify regression record: {e}")))?;
        if !has_passed_reg {
            return Err(ArxError::AdapterRejected(
                "no passed regression record bound to active adapter version and SHA-256"
                    .to_string(),
            ));
        }
        Ok(proposal)
    }

    /// Atomically transition an adapter proposal's lifecycle state inside a
    /// `BEGIN IMMEDIATE` transaction, enforcing [`AdapterLifecycleState::can_transition_to`].
    pub fn transition_adapter_state(
        &self,
        adapter_id: &AdapterId,
        next_state: AdapterLifecycleState,
        actor: &str,
        note: Option<&str>,
        now_ms: i64,
    ) -> ArxResult<AdapterProposal> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| ArxError::Storage(format!("failed to start state transition tx: {e}")))?;

        let raw: String = tx
            .query_row(
                "SELECT payload_json FROM adapter_proposals WHERE adapter_id = ?1",
                [&adapter_id.0],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to load adapter proposal: {e}")))?
            .ok_or_else(|| ArxError::NotFound(format!("adapter '{}' not found", adapter_id.0)))?;

        let mut proposal: AdapterProposal = serde_json::from_str(&raw)
            .map_err(|e| ArxError::Storage(format!("corrupt adapter proposal json: {e}")))?;

        let prev_state = proposal.lifecycle_state;
        if !prev_state.can_transition_to(next_state) {
            return Err(ArxError::Validation(format!(
                "invalid adapter lifecycle transition {:?} -> {:?} for '{}'",
                prev_state, next_state, adapter_id.0
            )));
        }

        if next_state == AdapterLifecycleState::Validated {
            proposal.spec.validation_status = ValidationStatus::Passed;
        } else if next_state == AdapterLifecycleState::Rejected {
            proposal.spec.validation_status = ValidationStatus::Failed;
            proposal.approval_actor = Some(actor.to_string());
            proposal.approval_note = note.map(str::to_string);
            proposal.decision_at_ms = Some(now_ms);
        } else if next_state == AdapterLifecycleState::Approved
            || next_state == AdapterLifecycleState::Active
        {
            if proposal.spec.validation_status != ValidationStatus::Passed {
                return Err(ArxError::Validation(format!(
                    "cannot transition '{}' to {:?}: validation_status is {:?}",
                    adapter_id.0, next_state, proposal.spec.validation_status
                )));
            }
            let recomputed = compute_ops_sha256_store(&proposal.spec.transform_ops)?;
            if recomputed != proposal.spec.artifact_sha256 {
                return Err(ArxError::AdapterRejected(format!(
                    "cannot transition '{}': artifact_sha256 mismatch",
                    adapter_id.0
                )));
            }
            let has_passed_reg: bool = tx
                .query_row(
                    "SELECT EXISTS(
                        SELECT 1 FROM adapter_regressions
                        WHERE adapter_id = ?1 AND version = ?2 AND artifact_sha256 = ?3 AND passed = 1
                    )",
                    rusqlite::params![
                        adapter_id.0,
                        proposal.version as i64,
                        proposal.spec.artifact_sha256,
                    ],
                    |r| r.get(0),
                )
                .map_err(|e| {
                    ArxError::Storage(format!("failed to check regression binding: {e}"))
                })?;
            if !has_passed_reg {
                return Err(ArxError::Validation(format!(
                    "cannot transition '{}' to {:?}: missing passed regression for version {} and artifact_sha256 {}",
                    adapter_id.0, next_state, proposal.version, proposal.spec.artifact_sha256
                )));
            }

            if next_state == AdapterLifecycleState::Approved {
                proposal.approval_actor = Some(actor.to_string());
                proposal.approval_note = note.map(str::to_string);
                proposal.decision_at_ms = Some(now_ms);
            } else {
                // Active: supersede any existing ACTIVE adapter on this endpoint atomically.
                let prev_active_raw: Option<String> = tx
                    .query_row(
                        "SELECT payload_json FROM adapter_proposals
                         WHERE endpoint_id = ?1 AND lifecycle_state = 'ACTIVE' AND adapter_id != ?2
                         ORDER BY version DESC LIMIT 1",
                        rusqlite::params![proposal.spec.endpoint_id.0, adapter_id.0],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(|e| {
                        ArxError::Storage(format!("failed to check active adapter: {e}"))
                    })?;

                if let Some(pa_raw) = prev_active_raw {
                    let mut prev_active: AdapterProposal = serde_json::from_str(&pa_raw)
                        .map_err(|e| ArxError::Storage(format!("corrupt active adapter: {e}")))?;
                    proposal.previous_adapter_id = Some(prev_active.spec.adapter_id.clone());
                    prev_active.lifecycle_state = AdapterLifecycleState::RolledBack;
                    let pa_json = serde_json::to_string(&prev_active)
                        .map_err(|e| ArxError::Internal(e.to_string()))?;
                    tx.execute(
                        "UPDATE adapter_proposals SET lifecycle_state = 'ROLLED_BACK', payload_json = ?1 WHERE adapter_id = ?2",
                        rusqlite::params![pa_json, prev_active.spec.adapter_id.0],
                    )
                    .map_err(|e| ArxError::Storage(format!("failed to supersede active adapter: {e}")))?;
                    tx.execute(
                        "INSERT INTO adapter_state_history (adapter_id, endpoint_id, from_state, to_state, actor, note, changed_at_ms)
                         VALUES (?1, ?2, 'ACTIVE', 'ROLLED_BACK', ?3, ?4, ?5)",
                        rusqlite::params![
                            prev_active.spec.adapter_id.0,
                            prev_active.spec.endpoint_id.0,
                            actor,
                            format!("superseded by {}", adapter_id.0),
                            now_ms,
                        ],
                    )
                    .map_err(|e| ArxError::Storage(format!("failed to record supersede history: {e}")))?;
                }
            }
        }

        proposal.lifecycle_state = next_state;
        let updated_json =
            serde_json::to_string(&proposal).map_err(|e| ArxError::Internal(e.to_string()))?;
        let from_str =
            serde_json::to_string(&prev_state).map_err(|e| ArxError::Internal(e.to_string()))?;
        let to_str =
            serde_json::to_string(&next_state).map_err(|e| ArxError::Internal(e.to_string()))?;

        tx.execute(
            "UPDATE adapter_proposals
             SET lifecycle_state = ?1, previous_adapter_id = ?2, payload_json = ?3
             WHERE adapter_id = ?4",
            rusqlite::params![
                to_str.trim_matches('"'),
                proposal.previous_adapter_id.as_ref().map(|a| a.0.as_str()),
                updated_json,
                adapter_id.0,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to update adapter state: {e}")))?;

        tx.execute(
            "INSERT INTO adapter_state_history (adapter_id, endpoint_id, from_state, to_state, actor, note, changed_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                adapter_id.0,
                proposal.spec.endpoint_id.0,
                from_str.trim_matches('"'),
                to_str.trim_matches('"'),
                actor,
                note,
                now_ms,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to append adapter history: {e}")))?;

        tx.commit()
            .map_err(|e| ArxError::Storage(format!("failed to commit state transition: {e}")))?;
        Ok(proposal)
    }

    /// Atomically roll back the currently `ACTIVE` adapter for `endpoint_id`,
    /// restoring its `previous_adapter_id` (if any) to `ACTIVE`.
    pub fn rollback_active_adapter(
        &self,
        endpoint_id: &EndpointId,
        actor: &str,
        reason: &str,
        now_ms: i64,
    ) -> ArxResult<(AdapterId, Option<AdapterId>)> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| ArxError::Storage(format!("failed to start rollback tx: {e}")))?;

        let active_raw: String = tx
            .query_row(
                "SELECT payload_json FROM adapter_proposals
                 WHERE endpoint_id = ?1 AND lifecycle_state = 'ACTIVE'
                 ORDER BY version DESC LIMIT 1",
                [&endpoint_id.0],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query active adapter: {e}")))?
            .ok_or_else(|| {
                ArxError::NotFound(format!(
                    "no active adapter for endpoint '{}'",
                    endpoint_id.0
                ))
            })?;

        let mut active: AdapterProposal = serde_json::from_str(&active_raw)
            .map_err(|e| ArxError::Storage(format!("corrupt active adapter json: {e}")))?;
        let rolled_back_id = active.spec.adapter_id.clone();
        let restored_id = active.previous_adapter_id.clone();

        active.lifecycle_state = AdapterLifecycleState::RolledBack;
        let active_json =
            serde_json::to_string(&active).map_err(|e| ArxError::Internal(e.to_string()))?;
        tx.execute(
            "UPDATE adapter_proposals SET lifecycle_state = 'ROLLED_BACK', payload_json = ?1 WHERE adapter_id = ?2",
            rusqlite::params![active_json, rolled_back_id.0],
        )
        .map_err(|e| ArxError::Storage(format!("failed to mark adapter rolled back: {e}")))?;

        tx.execute(
            "INSERT INTO adapter_state_history (adapter_id, endpoint_id, from_state, to_state, actor, note, changed_at_ms)
             VALUES (?1, ?2, 'ACTIVE', 'ROLLED_BACK', ?3, ?4, ?5)",
            rusqlite::params![rolled_back_id.0, endpoint_id.0, actor, reason, now_ms],
        )
        .map_err(|e| ArxError::Storage(format!("failed to record rollback history: {e}")))?;

        if let Some(ref prev_id) = restored_id {
            let prev_raw: String = tx
                .query_row(
                    "SELECT payload_json FROM adapter_proposals WHERE adapter_id = ?1",
                    [&prev_id.0],
                    |r| r.get(0),
                )
                .map_err(|e| ArxError::Storage(format!("failed to load previous adapter: {e}")))?;
            let mut prev: AdapterProposal = serde_json::from_str(&prev_raw)
                .map_err(|e| ArxError::Storage(format!("corrupt previous adapter: {e}")))?;
            if !prev
                .lifecycle_state
                .can_transition_to(AdapterLifecycleState::Active)
            {
                return Err(ArxError::Validation(format!(
                    "cannot restore previous adapter '{}' from {:?}",
                    prev_id.0, prev.lifecycle_state
                )));
            }
            prev.lifecycle_state = AdapterLifecycleState::Active;
            let prev_json =
                serde_json::to_string(&prev).map_err(|e| ArxError::Internal(e.to_string()))?;
            tx.execute(
                "UPDATE adapter_proposals SET lifecycle_state = 'ACTIVE', payload_json = ?1 WHERE adapter_id = ?2",
                rusqlite::params![prev_json, prev_id.0],
            )
            .map_err(|e| ArxError::Storage(format!("failed to restore previous adapter: {e}")))?;
            tx.execute(
                "INSERT INTO adapter_state_history (adapter_id, endpoint_id, from_state, to_state, actor, note, changed_at_ms)
                 VALUES (?1, ?2, 'ROLLED_BACK', 'ACTIVE', ?3, ?4, ?5)",
                rusqlite::params![
                    prev_id.0,
                    endpoint_id.0,
                    actor,
                    format!("restored after rollback of {}", rolled_back_id.0),
                    now_ms,
                ],
            )
            .map_err(|e| ArxError::Storage(format!("failed to record restore history: {e}")))?;
        }

        tx.commit()
            .map_err(|e| ArxError::Storage(format!("failed to commit rollback tx: {e}")))?;
        Ok((rolled_back_id, restored_id))
    }

    /// List append-only adapter lifecycle history for `endpoint_id`.
    pub fn list_adapter_history(
        &self,
        endpoint_id: &EndpointId,
    ) -> ArxResult<Vec<AdapterHistoryEntry>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT seq_id, adapter_id, endpoint_id, from_state, to_state, actor, note, changed_at_ms
                 FROM adapter_state_history WHERE endpoint_id = ?1 ORDER BY seq_id ASC",
            )
            .map_err(|e| ArxError::Storage(format!("failed to prepare adapter history query: {e}")))?;
        let rows = stmt
            .query_map([&endpoint_id.0], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            })
            .map_err(|e| ArxError::Storage(format!("failed to query adapter history: {e}")))?;

        let mut out = Vec::new();
        for row in rows {
            let (seq_id, adp_id, ep_id, from_opt, to_raw, actor, note, changed_at_ms) =
                row.map_err(|e| ArxError::Storage(e.to_string()))?;
            let from_state = match from_opt {
                Some(s) => Some(
                    serde_json::from_str::<AdapterLifecycleState>(&format!("\"{s}\""))
                        .map_err(|e| ArxError::Storage(format!("corrupt from_state '{s}': {e}")))?,
                ),
                None => None,
            };
            let to_state: AdapterLifecycleState = serde_json::from_str(&format!("\"{to_raw}\""))
                .map_err(|e| ArxError::Storage(format!("corrupt to_state '{to_raw}': {e}")))?;
            out.push(AdapterHistoryEntry {
                seq_id,
                adapter_id: AdapterId(adp_id),
                endpoint_id: EndpointId(ep_id),
                from_state,
                to_state,
                actor,
                note,
                changed_at_ms,
            });
        }
        Ok(out)
    }

    /// Upsert a [`DependencyNode`] with bounded graph size (`MAX_GRAPH_NODES = 10_000`).
    pub fn upsert_dependency_node(&self, node: &DependencyNode) -> ArxResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| ArxError::Storage(format!("failed to start node tx: {e}")))?;
        Self::upsert_dependency_node_tx(&tx, node)?;
        tx.commit()
            .map_err(|e| ArxError::Storage(format!("failed to commit node tx: {e}")))?;
        Ok(())
    }

    /// Upsert a [`DependencyNode`] and enqueue a durable audit outbox entry atomically.
    pub fn upsert_dependency_node_audited(
        &self,
        node: &DependencyNode,
        audit_input: &AuditEntryInput,
        now_ms: i64,
    ) -> ArxResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| ArxError::Storage(format!("failed to start node tx: {e}")))?;
        Self::upsert_dependency_node_tx(&tx, node)?;
        Self::enqueue_audit_outbox_tx(&tx, audit_input, now_ms)?;
        tx.commit()
            .map_err(|e| ArxError::Storage(format!("failed to commit node tx: {e}")))?;
        Ok(())
    }

    fn upsert_dependency_node_tx(tx: &Transaction<'_>, node: &DependencyNode) -> ArxResult<()> {
        const MAX_GRAPH_NODES: i64 = 10_000;
        let count: i64 = tx
            .query_row("SELECT COUNT(*) FROM dependency_nodes", [], |r| r.get(0))
            .map_err(|e| ArxError::Storage(format!("failed to count nodes: {e}")))?;
        let existing_created_ms: Option<i64> = tx
            .query_row(
                "SELECT created_at_ms FROM dependency_nodes WHERE node_id = ?1",
                [&node.node_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to check node existence: {e}")))?;
        if existing_created_ms.is_none() && count >= MAX_GRAPH_NODES {
            return Err(ArxError::PayloadTooLarge(format!(
                "dependency graph node limit ({MAX_GRAPH_NODES}) reached"
            )));
        }

        let mut persisted_node = node.clone();
        if let Some(orig_ts) = existing_created_ms {
            persisted_node.created_at_ms = orig_ts;
        }

        let kind = serde_json::to_string(&persisted_node.kind)
            .map_err(|e| ArxError::Internal(e.to_string()))?;
        let crit = serde_json::to_string(&persisted_node.criticality)
            .map_err(|e| ArxError::Internal(e.to_string()))?;
        let payload_json = serde_json::to_string(&persisted_node)
            .map_err(|e| ArxError::Internal(e.to_string()))?;

        tx.execute(
            "INSERT INTO dependency_nodes (node_id, kind, name, criticality, endpoint_id, payload_json, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(node_id) DO UPDATE SET
                kind = excluded.kind,
                name = excluded.name,
                criticality = excluded.criticality,
                endpoint_id = excluded.endpoint_id,
                payload_json = excluded.payload_json",
            rusqlite::params![
                persisted_node.node_id,
                kind.trim_matches('"'),
                persisted_node.name,
                crit.trim_matches('"'),
                persisted_node.endpoint_id.as_ref().map(|e| e.0.as_str()),
                payload_json,
                persisted_node.created_at_ms,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to upsert dependency node: {e}")))?;
        Ok(())
    }

    /// Retrieve a [`DependencyNode`] by ID.
    pub fn get_dependency_node(&self, node_id: &str) -> ArxResult<Option<DependencyNode>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let raw_opt: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM dependency_nodes WHERE node_id = ?1",
                [node_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query dependency node: {e}")))?;
        match raw_opt {
            Some(raw) => serde_json::from_str(&raw)
                .map(Some)
                .map_err(|e| ArxError::Storage(format!("corrupt dependency node json: {e}"))),
            None => Ok(None),
        }
    }

    /// List all [`DependencyNode`]s deterministically ordered by `node_id`.
    pub fn list_dependency_nodes(&self) -> ArxResult<Vec<DependencyNode>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare("SELECT payload_json FROM dependency_nodes ORDER BY node_id ASC")
            .map_err(|e| ArxError::Storage(format!("failed to prepare list nodes: {e}")))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| ArxError::Storage(format!("failed to query nodes: {e}")))?;
        let mut out = Vec::new();
        for r in rows {
            let raw = r.map_err(|e| ArxError::Storage(e.to_string()))?;
            let node: DependencyNode = serde_json::from_str(&raw)
                .map_err(|e| ArxError::Storage(format!("corrupt dependency node json: {e}")))?;
            out.push(node);
        }
        Ok(out)
    }

    /// Upsert a [`DependencyEdge`] with confidence bounds, evidence provenance checks,
    /// logical uniqueness, and `MAX_GRAPH_EDGES = 50_000`.
    pub fn upsert_dependency_edge(&self, edge: &DependencyEdge) -> ArxResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| ArxError::Storage(format!("failed to start edge tx: {e}")))?;
        Self::upsert_dependency_edge_tx(&tx, edge)?;
        tx.commit()
            .map_err(|e| ArxError::Storage(format!("failed to commit edge tx: {e}")))?;
        Ok(())
    }

    /// Upsert a [`DependencyEdge`] and enqueue a durable audit outbox entry atomically.
    pub fn upsert_dependency_edge_audited(
        &self,
        edge: &DependencyEdge,
        audit_input: &AuditEntryInput,
        now_ms: i64,
    ) -> ArxResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| ArxError::Storage(format!("failed to start edge tx: {e}")))?;
        Self::upsert_dependency_edge_tx(&tx, edge)?;
        Self::enqueue_audit_outbox_tx(&tx, audit_input, now_ms)?;
        tx.commit()
            .map_err(|e| ArxError::Storage(format!("failed to commit edge tx: {e}")))?;
        Ok(())
    }

    fn validate_edge_evidence_tx(tx: &Transaction<'_>, edge: &DependencyEdge) -> ArxResult<()> {
        match edge.evidence_kind {
            DependencyEvidenceKind::ObservedRuntimeAccess => {
                let ref_id = edge.evidence_ref.as_deref().filter(|s| !s.trim().is_empty()).ok_or_else(|| {
                    ArxError::Validation(
                        "ObservedRuntimeAccess edge requires non-empty evidence_ref (observation_id)"
                            .to_string(),
                    )
                })?;
                let exists: bool = tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM observations WHERE observation_id = ?1)",
                        [ref_id],
                        |r| r.get(0),
                    )
                    .map_err(|e| ArxError::Storage(format!("evidence lookup failed: {e}")))?;
                if !exists {
                    return Err(ArxError::Validation(format!(
                        "ObservedRuntimeAccess evidence_ref '{ref_id}' does not exist in observations"
                    )));
                }
            }
            DependencyEvidenceKind::AdapterTransformation => {
                let ref_id = edge
                    .evidence_ref
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| {
                        ArxError::Validation(
                        "AdapterTransformation edge requires non-empty evidence_ref (adapter_id)"
                            .to_string(),
                    )
                    })?;
                let exists: bool = tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM adapter_proposals WHERE adapter_id = ?1)",
                        [ref_id],
                        |r| r.get(0),
                    )
                    .map_err(|e| ArxError::Storage(format!("evidence lookup failed: {e}")))?;
                if !exists {
                    return Err(ArxError::Validation(format!(
                        "AdapterTransformation evidence_ref '{ref_id}' does not exist in adapter_proposals"
                    )));
                }
            }
            DependencyEvidenceKind::ConsumerContract | DependencyEvidenceKind::TestFixture => {
                if edge
                    .evidence_ref
                    .as_deref()
                    .map(|s| s.trim().is_empty())
                    .unwrap_or(true)
                {
                    return Err(ArxError::Validation(format!(
                        "{:?} edge requires non-empty evidence_ref",
                        edge.evidence_kind
                    )));
                }
            }
            DependencyEvidenceKind::ExplicitRegistration
            | DependencyEvidenceKind::ManualDeclaration => {}
        }
        Ok(())
    }

    fn upsert_dependency_edge_tx(tx: &Transaction<'_>, edge: &DependencyEdge) -> ArxResult<()> {
        const MAX_GRAPH_EDGES: i64 = 50_000;
        if !(0.0..=1.0).contains(&edge.confidence) {
            return Err(ArxError::Validation(format!(
                "edge confidence must be in [0.0, 1.0], got {}",
                edge.confidence
            )));
        }
        if edge.from_node_id == edge.to_node_id {
            return Err(ArxError::Validation(format!(
                "self-loop edge forbidden on '{}'",
                edge.from_node_id
            )));
        }

        Self::validate_edge_evidence_tx(tx, edge)?;

        let count: i64 = tx
            .query_row("SELECT COUNT(*) FROM dependency_edges", [], |r| r.get(0))
            .map_err(|e| ArxError::Storage(format!("failed to count edges: {e}")))?;
        let existing_first_ms: Option<i64> = tx
            .query_row(
                "SELECT first_observed_ms FROM dependency_edges WHERE edge_id = ?1",
                [&edge.edge_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to check edge existence: {e}")))?;
        if existing_first_ms.is_none() && count >= MAX_GRAPH_EDGES {
            return Err(ArxError::PayloadTooLarge(format!(
                "dependency graph edge limit ({MAX_GRAPH_EDGES}) reached"
            )));
        }

        let rel =
            serde_json::to_string(&edge.relation).map_err(|e| ArxError::Internal(e.to_string()))?;
        let rel_str = rel.trim_matches('"');
        let ptr_key = edge.field_pointer.as_deref().unwrap_or("");
        let dup_edge_id: Option<String> = tx
            .query_row(
                "SELECT edge_id FROM dependency_edges
                 WHERE from_node_id = ?1 AND to_node_id = ?2 AND relation = ?3
                   AND COALESCE(field_pointer, '') = ?4 AND edge_id != ?5
                 LIMIT 1",
                rusqlite::params![
                    edge.from_node_id,
                    edge.to_node_id,
                    rel_str,
                    ptr_key,
                    edge.edge_id
                ],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| {
                ArxError::Storage(format!("failed to check logical edge uniqueness: {e}"))
            })?;
        if let Some(existing_id) = dup_edge_id {
            return Err(ArxError::Validation(format!(
                "duplicate logical dependency edge already registered as '{existing_id}'"
            )));
        }

        let mut persisted_edge = edge.clone();
        if let Some(orig_first) = existing_first_ms {
            persisted_edge.first_observed_ms = orig_first;
        }

        let ev = serde_json::to_string(&persisted_edge.evidence_kind)
            .map_err(|e| ArxError::Internal(e.to_string()))?;
        let payload_json = serde_json::to_string(&persisted_edge)
            .map_err(|e| ArxError::Internal(e.to_string()))?;

        tx.execute(
            "INSERT INTO dependency_edges (
                edge_id, from_node_id, to_node_id, relation, field_pointer,
                evidence_kind, confidence, first_observed_ms, last_observed_ms, payload_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(edge_id) DO UPDATE SET
                from_node_id = excluded.from_node_id,
                to_node_id = excluded.to_node_id,
                relation = excluded.relation,
                field_pointer = excluded.field_pointer,
                evidence_kind = excluded.evidence_kind,
                confidence = excluded.confidence,
                last_observed_ms = excluded.last_observed_ms,
                payload_json = excluded.payload_json",
            rusqlite::params![
                persisted_edge.edge_id,
                persisted_edge.from_node_id,
                persisted_edge.to_node_id,
                rel_str,
                persisted_edge.field_pointer,
                ev.trim_matches('"'),
                persisted_edge.confidence,
                persisted_edge.first_observed_ms,
                persisted_edge.last_observed_ms,
                payload_json,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to upsert dependency edge: {e}")))?;
        Ok(())
    }

    /// List all [`DependencyEdge`]s deterministically ordered by `edge_id`.
    pub fn list_dependency_edges(&self) -> ArxResult<Vec<DependencyEdge>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare("SELECT payload_json FROM dependency_edges ORDER BY edge_id ASC")
            .map_err(|e| ArxError::Storage(format!("failed to prepare list edges: {e}")))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| ArxError::Storage(format!("failed to query edges: {e}")))?;
        let mut out = Vec::new();
        for r in rows {
            let raw = r.map_err(|e| ArxError::Storage(e.to_string()))?;
            let edge: DependencyEdge = serde_json::from_str(&raw)
                .map_err(|e| ArxError::Storage(format!("corrupt dependency edge json: {e}")))?;
            out.push(edge);
        }
        Ok(out)
    }

    /// Persist an [`ImpactAnalysisRun`] and its findings transactionally.
    pub fn save_impact_run(&self, run: &ImpactAnalysisRun) -> ArxResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| ArxError::Storage(format!("failed to start impact run tx: {e}")))?;
        Self::save_impact_run_tx(&tx, run, None)?;
        tx.commit()
            .map_err(|e| ArxError::Storage(format!("failed to commit impact run tx: {e}")))?;
        Ok(())
    }

    /// Persist an [`ImpactAnalysisRun`], its immutable [`ImpactRunSnapshot`], and an
    /// audit outbox entry inside a single atomic SQLite transaction.
    pub fn save_impact_run_with_snapshot_audited(
        &self,
        run: &ImpactAnalysisRun,
        snapshot: &ImpactRunSnapshot,
        audit_input: &AuditEntryInput,
        now_ms: i64,
    ) -> ArxResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| ArxError::Storage(format!("failed to start impact run tx: {e}")))?;
        Self::save_impact_run_tx(&tx, run, Some(snapshot))?;
        Self::enqueue_audit_outbox_tx(&tx, audit_input, now_ms)?;
        tx.commit()
            .map_err(|e| ArxError::Storage(format!("failed to commit impact run tx: {e}")))?;
        Ok(())
    }

    fn save_impact_run_tx(
        tx: &Transaction<'_>,
        run: &ImpactAnalysisRun,
        snapshot: Option<&ImpactRunSnapshot>,
    ) -> ArxResult<()> {
        let tier = serde_json::to_string(&run.overall_tier)
            .map_err(|e| ArxError::Internal(e.to_string()))?;
        let payload_json =
            serde_json::to_string(run).map_err(|e| ArxError::Internal(e.to_string()))?;

        tx.execute(
            "INSERT INTO impact_runs (
                run_id, endpoint_id, drift_report_id, analyzed_at_ms,
                overall_impact_score, overall_tier, blast_radius_count, payload_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                run.run_id,
                run.endpoint_id.0,
                run.drift_report_id,
                run.analyzed_at_ms,
                i64::from(run.overall_impact_score),
                tier.trim_matches('"'),
                run.blast_radius_count as i64,
                payload_json,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to insert impact run: {e}")))?;

        for (idx, f) in run.findings.iter().enumerate() {
            let prot = serde_json::to_string(&f.protection_status)
                .map_err(|e| ArxError::Internal(e.to_string()))?;
            let f_json = serde_json::to_string(f).map_err(|e| ArxError::Internal(e.to_string()))?;
            tx.execute(
                "INSERT INTO impact_findings (
                    finding_id, run_id, node_id, is_direct, hop_distance,
                    raw_impact_score, residual_impact_score, protection_status, payload_json
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![
                    format!("{}-f{idx:04}", run.run_id),
                    run.run_id,
                    f.node_id,
                    i64::from(f.is_direct),
                    f.hop_distance as i64,
                    f.raw_impact_score,
                    f.residual_impact_score,
                    prot.trim_matches('"'),
                    f_json,
                ],
            )
            .map_err(|e| ArxError::Storage(format!("failed to insert impact finding: {e}")))?;
        }

        if let Some(snap) = snapshot {
            let snap_json =
                serde_json::to_string(snap).map_err(|e| ArxError::Internal(e.to_string()))?;
            tx.execute(
                "INSERT INTO impact_run_snapshots (
                    run_id, algorithm_version, snapshot_sha256, snapshot_json, created_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![
                    snap.run_id,
                    snap.algorithm_version,
                    snap.snapshot_sha256,
                    snap_json,
                    run.analyzed_at_ms,
                ],
            )
            .map_err(|e| ArxError::Storage(format!("failed to insert impact snapshot: {e}")))?;
        }

        Ok(())
    }

    /// Retrieve an immutable [`ImpactRunSnapshot`] by run ID and verify its stored digest.
    pub fn get_impact_run_snapshot(&self, run_id: &str) -> ArxResult<Option<ImpactRunSnapshot>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let row: Option<(String, String)> = conn
            .query_row(
                "SELECT snapshot_sha256, snapshot_json FROM impact_run_snapshots WHERE run_id = ?1",
                [run_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query impact snapshot: {e}")))?;
        let Some((expected_sha, raw)) = row else {
            return Ok(None);
        };
        let snap: ImpactRunSnapshot = serde_json::from_str(&raw)
            .map_err(|e| ArxError::Storage(format!("corrupt impact snapshot json: {e}")))?;
        if snap.snapshot_sha256 != expected_sha {
            return Err(ArxError::Storage(
                "impact snapshot SHA-256 mismatch".to_string(),
            ));
        }
        Ok(Some(snap))
    }

    fn enqueue_audit_outbox_tx(
        tx: &Transaction<'_>,
        input: &AuditEntryInput,
        now_ms: i64,
    ) -> ArxResult<String> {
        let outbox_id = format!("obx-{}", new_uuid_v4());
        let payload_json =
            serde_json::to_string(&input.payload).map_err(|e| ArxError::Internal(e.to_string()))?;
        tx.execute(
            "INSERT INTO audit_outbox (
                outbox_id, actor, action, resource_id, payload_json, status, attempts, created_at_ms
             ) VALUES (?1, ?2, ?3, ?4, ?5, 'PENDING', 0, ?6)",
            rusqlite::params![
                outbox_id,
                input.actor,
                input.action,
                input.resource_id,
                payload_json,
                now_ms,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to enqueue audit outbox: {e}")))?;
        Ok(outbox_id)
    }

    /// Claim and deliver pending/failed/stale-in-flight audit outbox entries idempotently.
    /// Transitions entries to `DELIVERED`, `FAILED`, or `DEAD_LETTER` (`attempts >= 5`).
    pub fn flush_audit_outbox(&self, audit: &dyn AuditSink, now_ms: i64) -> ArxResult<usize> {
        const MAX_OUTBOX_ATTEMPTS: i64 = 5;
        const STALE_IN_FLIGHT_MS: i64 = 30_000;

        let claimed: Vec<(String, String, String, String, String, i64)> = {
            let mut conn = self
                .conn
                .lock()
                .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
            let tx = conn
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|e| ArxError::Storage(format!("failed to start outbox claim tx: {e}")))?;
            let stale_cutoff = now_ms - STALE_IN_FLIGHT_MS;
            let mut items = Vec::new();
            {
                let mut stmt = tx
                    .prepare(
                        "SELECT outbox_id, actor, action, resource_id, payload_json, attempts
                         FROM audit_outbox
                         WHERE (status IN ('PENDING', 'FAILED')
                                OR (status = 'IN_FLIGHT' AND COALESCE(claimed_at_ms, 0) <= ?1))
                           AND attempts < ?2
                         ORDER BY created_at_ms ASC, rowid ASC
                         LIMIT 100",
                    )
                    .map_err(|e| ArxError::Storage(format!("failed to query audit outbox: {e}")))?;
                let rows = stmt
                    .query_map(rusqlite::params![stale_cutoff, MAX_OUTBOX_ATTEMPTS], |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                        ))
                    })
                    .map_err(|e| ArxError::Storage(format!("failed to read audit outbox: {e}")))?;
                for r in rows {
                    items.push(r.map_err(|e| ArxError::Storage(e.to_string()))?);
                }
            }
            for (outbox_id, _, _, _, _, _) in &items {
                tx.execute(
                    "UPDATE audit_outbox
                     SET status = 'IN_FLIGHT', claimed_at_ms = ?2
                     WHERE outbox_id = ?1",
                    rusqlite::params![outbox_id, now_ms],
                )
                .map_err(|e| ArxError::Storage(format!("failed to claim outbox row: {e}")))?;
            }
            tx.commit()
                .map_err(|e| ArxError::Storage(format!("failed to commit outbox claim: {e}")))?;
            items
        };

        let mut delivered = 0usize;
        for (outbox_id, actor, action, resource_id, payload_json, attempts) in claimed {
            let payload: serde_json::Value = serde_json::from_str(&payload_json)
                .map_err(|e| ArxError::Storage(format!("corrupt outbox payload: {e}")))?;
            match audit.append_idempotent(
                &outbox_id,
                AuditEntryInput {
                    actor,
                    action,
                    resource_id,
                    payload,
                },
            ) {
                Ok(_) => {
                    let conn = self
                        .conn
                        .lock()
                        .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
                    conn.execute(
                        "UPDATE audit_outbox
                         SET status = 'DELIVERED', attempts = attempts + 1,
                             last_error = NULL, delivered_at_ms = ?2
                         WHERE outbox_id = ?1",
                        rusqlite::params![outbox_id, now_ms],
                    )
                    .map_err(|e| {
                        ArxError::Storage(format!("failed to mark outbox delivered: {e}"))
                    })?;
                    delivered += 1;
                }
                Err(err) => {
                    let next_attempts = attempts + 1;
                    let next_status = if next_attempts >= MAX_OUTBOX_ATTEMPTS {
                        "DEAD_LETTER"
                    } else {
                        "FAILED"
                    };
                    let dead_ts = if next_status == "DEAD_LETTER" {
                        Some(now_ms)
                    } else {
                        None
                    };
                    let conn = self
                        .conn
                        .lock()
                        .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
                    let _ = conn.execute(
                        "UPDATE audit_outbox
                         SET status = ?2, attempts = ?3, last_error = ?4,
                             dead_lettered_at_ms = COALESCE(?5, dead_lettered_at_ms)
                         WHERE outbox_id = ?1",
                        rusqlite::params![
                            outbox_id,
                            next_status,
                            next_attempts,
                            err.to_string(),
                            dead_ts
                        ],
                    );
                    return Err(err);
                }
            }
        }
        Ok(delivered)
    }

    /// Count undelivered entries in `audit_outbox`.
    pub fn pending_audit_outbox_count(&self) -> ArxResult<usize> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM audit_outbox WHERE status != 'DELIVERED'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| ArxError::Storage(format!("failed to count pending outbox: {e}")))?;
        Ok(count as usize)
    }

    /// List audit outbox rows `(outbox_id, status, attempts, last_error)` for observability.
    #[allow(clippy::type_complexity)]
    pub fn list_audit_outbox(
        &self,
        status_filter: Option<&str>,
    ) -> ArxResult<Vec<(String, String, i64, Option<String>)>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let mut out = Vec::new();
        if let Some(st) = status_filter {
            let mut stmt = conn
                .prepare(
                    "SELECT outbox_id, status, attempts, last_error
                     FROM audit_outbox WHERE status = ?1
                     ORDER BY created_at_ms ASC, rowid ASC",
                )
                .map_err(|e| ArxError::Storage(format!("failed to query outbox list: {e}")))?;
            let rows = stmt
                .query_map([st], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(|e| ArxError::Storage(format!("failed to map outbox list: {e}")))?;
            for r in rows {
                out.push(r.map_err(|e| ArxError::Storage(e.to_string()))?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT outbox_id, status, attempts, last_error
                     FROM audit_outbox
                     ORDER BY created_at_ms ASC, rowid ASC",
                )
                .map_err(|e| ArxError::Storage(format!("failed to query outbox list: {e}")))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(|e| ArxError::Storage(format!("failed to map outbox list: {e}")))?;
            for r in rows {
                out.push(r.map_err(|e| ArxError::Storage(e.to_string()))?);
            }
        }
        Ok(out)
    }

    /// Retrieve an [`ImpactAnalysisRun`] by ID.
    pub fn get_impact_run(&self, run_id: &str) -> ArxResult<Option<ImpactAnalysisRun>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let raw_opt: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM impact_runs WHERE run_id = ?1",
                [run_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query impact run: {e}")))?;
        match raw_opt {
            Some(raw) => serde_json::from_str(&raw)
                .map(Some)
                .map_err(|e| ArxError::Storage(format!("corrupt impact run json: {e}"))),
            None => Ok(None),
        }
    }

    /// List historical [`ImpactAnalysisRun`]s.
    pub fn list_impact_runs(
        &self,
        endpoint_id: Option<&EndpointId>,
        limit: usize,
    ) -> ArxResult<Vec<ImpactAnalysisRun>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let clamped = limit.min(500) as i64;
        let mut out = Vec::new();
        if let Some(ep) = endpoint_id {
            let mut stmt = conn
                .prepare(
                    "SELECT payload_json FROM impact_runs
                     WHERE endpoint_id = ?1
                     ORDER BY analyzed_at_ms DESC, rowid DESC
                     LIMIT ?2",
                )
                .map_err(|e| {
                    ArxError::Storage(format!("failed to prepare list impact runs: {e}"))
                })?;
            let rows = stmt
                .query_map(rusqlite::params![&ep.0, clamped], |r| r.get::<_, String>(0))
                .map_err(|e| ArxError::Storage(format!("failed to query impact runs: {e}")))?;
            for r in rows {
                let raw = r.map_err(|e| ArxError::Storage(e.to_string()))?;
                out.push(
                    serde_json::from_str(&raw)
                        .map_err(|e| ArxError::Storage(format!("corrupt impact run json: {e}")))?,
                );
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT payload_json FROM impact_runs
                     ORDER BY analyzed_at_ms DESC, rowid DESC
                     LIMIT ?1",
                )
                .map_err(|e| {
                    ArxError::Storage(format!("failed to prepare list impact runs: {e}"))
                })?;
            let rows = stmt
                .query_map([clamped], |r| r.get::<_, String>(0))
                .map_err(|e| ArxError::Storage(format!("failed to query impact runs: {e}")))?;
            for r in rows {
                let raw = r.map_err(|e| ArxError::Storage(e.to_string()))?;
                out.push(
                    serde_json::from_str(&raw)
                        .map_err(|e| ArxError::Storage(format!("corrupt impact run json: {e}")))?,
                );
            }
        }
        Ok(out)
    }
}

fn compute_ops_sha256_store(ops: &[arx_core::TransformOp]) -> ArxResult<String> {
    let raw = serde_json::to_string(ops).map_err(|e| ArxError::Internal(e.to_string()))?;
    let mut hasher = Sha256::new();
    hasher.update(b"arx-transform-v1:");
    hasher.update(raw.as_bytes());
    Ok(hex::encode(hasher.finalize()))
}

impl StateStore for SqliteStore {
    fn upsert_endpoint(&self, endpoint: &ApiEndpoint, now_ms: i64) -> ArxResult<()> {
        SqliteStore::upsert_endpoint(self, endpoint, now_ms)
    }

    fn get_endpoint(&self, endpoint_id: &EndpointId) -> ArxResult<Option<ApiEndpoint>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        type EndpointRow = (
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            String,
        );
        let row_opt: Option<EndpointRow> = conn
            .query_row(
                "SELECT endpoint_id, service_name, method, path_template, base_url, auth_profile, tags_json
                 FROM endpoints WHERE endpoint_id = ?1",
                [&endpoint_id.0],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                        row.get(6)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query endpoint: {e}")))?;

        match row_opt {
            Some((
                id,
                service_name,
                method_str,
                path_template,
                base_url,
                auth_profile,
                tags_raw,
            )) => {
                let method: HttpMethod = serde_json::from_str(&format!("\"{method_str}\""))
                    .map_err(|e| ArxError::Storage(format!("corrupt endpoint method: {e}")))?;
                let tags = serde_json::from_str(&tags_raw)
                    .map_err(|e| ArxError::Storage(format!("corrupt endpoint tags: {e}")))?;
                Ok(Some(ApiEndpoint {
                    endpoint_id: EndpointId(id),
                    service_name,
                    method,
                    path_template,
                    base_url,
                    auth_profile,
                    tags,
                }))
            }
            None => Ok(None),
        }
    }

    fn save_observation(&self, obs: &ApiObservation) -> ArxResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let method =
            serde_json::to_string(&obs.method).map_err(|e| ArxError::Internal(e.to_string()))?;
        let outcome =
            serde_json::to_string(&obs.outcome).map_err(|e| ArxError::Internal(e.to_string()))?;
        let payload_json =
            serde_json::to_string(obs).map_err(|e| ArxError::Internal(e.to_string()))?;
        conn.execute(
            "INSERT INTO observations (
                observation_id, schema_version, endpoint_id, service_name, method,
                status_code, content_type, latency_ms, observed_at_ms, outcome,
                error_class, payload_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            rusqlite::params![
                obs.observation_id,
                obs.schema_version,
                obs.endpoint_id.0,
                obs.service_name,
                method.trim_matches('"'),
                obs.status_code.map(i64::from),
                obs.content_type,
                obs.latency_ms as i64,
                obs.observed_at_ms,
                outcome.trim_matches('"'),
                obs.error_class,
                payload_json,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to save observation: {e}")))?;
        Ok(())
    }

    fn list_observations(
        &self,
        endpoint_id: Option<&EndpointId>,
        limit: usize,
    ) -> ArxResult<Vec<ApiObservation>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let clamped_limit = (limit.min(500)) as i64;
        let mut out = Vec::new();
        if let Some(ep) = endpoint_id {
            let mut stmt = conn
                .prepare(
                    "SELECT payload_json FROM observations
                     WHERE endpoint_id = ?1
                     ORDER BY observed_at_ms DESC, rowid DESC
                     LIMIT ?2",
                )
                .map_err(|e| {
                    ArxError::Storage(format!("failed to prepare list_observations: {e}"))
                })?;
            let rows = stmt
                .query_map(rusqlite::params![&ep.0, clamped_limit], |row| {
                    row.get::<_, String>(0)
                })
                .map_err(|e| ArxError::Storage(format!("failed to query observations: {e}")))?;
            for r in rows {
                let raw = r.map_err(|e| ArxError::Storage(e.to_string()))?;
                let obs: ApiObservation = serde_json::from_str(&raw)
                    .map_err(|e| ArxError::Storage(format!("corrupt observation json: {e}")))?;
                out.push(obs);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT payload_json FROM observations
                     ORDER BY observed_at_ms DESC, rowid DESC
                     LIMIT ?1",
                )
                .map_err(|e| {
                    ArxError::Storage(format!("failed to prepare list_observations: {e}"))
                })?;
            let rows = stmt
                .query_map([clamped_limit], |row| row.get::<_, String>(0))
                .map_err(|e| ArxError::Storage(format!("failed to query observations: {e}")))?;
            for r in rows {
                let raw = r.map_err(|e| ArxError::Storage(e.to_string()))?;
                let obs: ApiObservation = serde_json::from_str(&raw)
                    .map_err(|e| ArxError::Storage(format!("corrupt observation json: {e}")))?;
                out.push(obs);
            }
        }
        Ok(out)
    }

    fn get_observation(&self, observation_id: &str) -> ArxResult<Option<ApiObservation>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let raw_opt: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM observations WHERE observation_id = ?1",
                [observation_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query observation: {e}")))?;

        match raw_opt {
            Some(raw) => serde_json::from_str(&raw)
                .map(Some)
                .map_err(|e| ArxError::Storage(format!("corrupt observation json: {e}"))),
            None => Ok(None),
        }
    }

    fn save_snapshot(&self, snap: &SchemaSnapshot) -> ArxResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let payload_json =
            serde_json::to_string(snap).map_err(|e| ArxError::Internal(e.to_string()))?;
        conn.execute(
            "INSERT INTO schema_snapshots (snapshot_id, endpoint_id, captured_at_ms, canonical_hash, payload_json)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                snap.snapshot_id.0,
                snap.endpoint_id.0,
                snap.captured_at_ms,
                snap.canonical_hash,
                payload_json,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to save snapshot: {e}")))?;
        Ok(())
    }

    fn latest_snapshot(&self, endpoint_id: &EndpointId) -> ArxResult<Option<SchemaSnapshot>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let json_opt: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM schema_snapshots
                 WHERE endpoint_id = ?1
                 ORDER BY captured_at_ms DESC
                 LIMIT 1",
                [&endpoint_id.0],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query latest snapshot: {e}")))?;

        match json_opt {
            Some(raw) => serde_json::from_str(&raw)
                .map(Some)
                .map_err(|e| ArxError::Storage(format!("corrupt snapshot json: {e}"))),
            None => Ok(None),
        }
    }

    fn save_fingerprint(&self, fp: &BehaviourFingerprint) -> ArxResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let payload_json =
            serde_json::to_string(fp).map_err(|e| ArxError::Internal(e.to_string()))?;
        conn.execute(
            "INSERT INTO behaviour_fingerprints (
                fingerprint_id, endpoint_id, captured_at_ms, sample_count,
                latency_p50_ms, latency_p95_ms, latency_p99_ms, payload_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(fingerprint_id) DO UPDATE SET
                captured_at_ms = excluded.captured_at_ms,
                sample_count = excluded.sample_count,
                latency_p50_ms = excluded.latency_p50_ms,
                latency_p95_ms = excluded.latency_p95_ms,
                latency_p99_ms = excluded.latency_p99_ms,
                payload_json = excluded.payload_json",
            rusqlite::params![
                fp.fingerprint_id,
                fp.endpoint_id.0,
                fp.captured_at_ms,
                fp.sample_count as i64,
                fp.latency_p50_ms as i64,
                fp.latency_p95_ms as i64,
                fp.latency_p99_ms as i64,
                payload_json,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to save fingerprint: {e}")))?;
        Ok(())
    }

    fn latest_fingerprint(
        &self,
        endpoint_id: &EndpointId,
    ) -> ArxResult<Option<BehaviourFingerprint>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let raw_opt: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM behaviour_fingerprints
                 WHERE endpoint_id = ?1
                 ORDER BY captured_at_ms DESC, rowid DESC
                 LIMIT 1",
                [&endpoint_id.0],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| ArxError::Storage(format!("failed to query latest fingerprint: {e}")))?;

        match raw_opt {
            Some(raw) => serde_json::from_str(&raw)
                .map(Some)
                .map_err(|e| ArxError::Storage(format!("corrupt fingerprint json: {e}"))),
            None => Ok(None),
        }
    }

    fn save_drift_events(&self, events: &[DriftEvent]) -> ArxResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let tx = conn
            .transaction()
            .map_err(|e| ArxError::Storage(format!("failed to start drift tx: {e}")))?;
        for ev in events {
            let kind = serde_json::to_string(&ev.drift_kind)
                .map_err(|e| ArxError::Internal(e.to_string()))?;
            let payload_json =
                serde_json::to_string(ev).map_err(|e| ArxError::Internal(e.to_string()))?;
            tx.execute(
                "INSERT INTO drift_events (event_id, endpoint_id, baseline_snapshot_id, current_snapshot_id, drift_kind, json_pointer, payload_json, detected_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![
                    ev.event_id,
                    ev.endpoint_id.0,
                    ev.baseline_snapshot_id.0,
                    ev.current_snapshot_id.0,
                    kind.trim_matches('"'),
                    ev.json_pointer,
                    payload_json,
                    ev.detected_at_ms,
                ],
            )
            .map_err(|e| ArxError::Storage(format!("failed to save drift event: {e}")))?;
        }
        tx.commit()
            .map_err(|e| ArxError::Storage(format!("failed to commit drift tx: {e}")))?;
        Ok(())
    }

    fn list_field_usages(&self, endpoint_id: &EndpointId) -> ArxResult<Vec<DependencyGraphEdge>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT edge_id, consumer_id, endpoint_id, json_pointer, access_mode, source_evidence, last_seen_ms
                 FROM field_usages WHERE endpoint_id = ?1",
            )
            .map_err(|e| ArxError::Storage(format!("failed to prepare field_usages query: {e}")))?;
        let rows = stmt
            .query_map([&endpoint_id.0], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            })
            .map_err(|e| ArxError::Storage(format!("failed to query field_usages: {e}")))?;

        let mut out = Vec::new();
        for row in rows {
            let (edge_id, consumer_id, ep_id, json_pointer, access_raw, source_raw, last_seen_ms) =
                row.map_err(|e| ArxError::Storage(e.to_string()))?;
            let access_mode: AccessMode = serde_json::from_str(&format!("\"{access_raw}\""))
                .map_err(|e| {
                    ArxError::Storage(format!("corrupt access_mode '{access_raw}': {e}"))
                })?;
            let source_evidence: EvidenceSource =
                serde_json::from_str(&format!("\"{source_raw}\"")).map_err(|e| {
                    ArxError::Storage(format!("corrupt source_evidence '{source_raw}': {e}"))
                })?;
            out.push(DependencyGraphEdge {
                edge_id,
                consumer_id,
                endpoint_id: EndpointId(ep_id),
                json_pointer,
                access_mode,
                source_evidence,
                last_seen_ms,
            });
        }
        Ok(out)
    }

    fn save_adapter(&self, spec: &AdapterSpec) -> ArxResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| ArxError::Storage("sqlite mutex poisoned".to_string()))?;
        let transform_json = serde_json::to_string(&spec.transform_ops)
            .map_err(|e| ArxError::Internal(e.to_string()))?;
        let status = serde_json::to_string(&spec.validation_status)
            .map_err(|e| ArxError::Internal(e.to_string()))?;
        conn.execute(
            "INSERT INTO adapter_versions (adapter_id, endpoint_id, from_snapshot_id, to_snapshot_id, transform_json, artifact_sha256, validation_status, is_active, generated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8)",
            rusqlite::params![
                spec.adapter_id.0,
                spec.endpoint_id.0,
                spec.from_snapshot_id.0,
                spec.to_snapshot_id.0,
                transform_json,
                spec.artifact_sha256,
                status.trim_matches('"'),
                spec.generated_at_ms,
            ],
        )
        .map_err(|e| ArxError::Storage(format!("failed to save adapter: {e}")))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arx_core::{HttpMethod, SnapshotId};
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn sqlite_initializes_and_migrates_idempotently() {
        let store = SqliteStore::open(Path::new(":memory:")).expect("open memory db");
        let first = store.migrate().expect("first migrate");
        assert_eq!(first, 8);
        let second = store.migrate().expect("second migrate");
        assert_eq!(second, 0);
        assert!(store.health_check().is_ok());
    }

    #[test]
    fn snapshot_save_and_latest_query_roundtrip() {
        let store = SqliteStore::open(Path::new(":memory:")).expect("open memory db");
        store.migrate().expect("migrate");

        let endpoint = ApiEndpoint {
            endpoint_id: EndpointId("ep-orders".to_string()),
            service_name: "orders".to_string(),
            method: HttpMethod::Get,
            path_template: "/v1/orders/{id}".to_string(),
            base_url: "https://api.example.com".to_string(),
            auth_profile: None,
            tags: BTreeMap::new(),
        };
        store
            .upsert_endpoint(&endpoint, 1000)
            .expect("upsert endpoint");

        let mut schemas = BTreeMap::new();
        schemas.insert(200, json!({"type": "object"}));
        let snap = SchemaSnapshot {
            snapshot_id: SnapshotId("snap-1".to_string()),
            endpoint_id: endpoint.endpoint_id.clone(),
            captured_at_ms: 2000,
            request_schema: None,
            response_schemas_by_status: schemas,
            canonical_hash: "abc123".to_string(),
        };
        store.save_snapshot(&snap).expect("save snapshot");

        let loaded = store
            .latest_snapshot(&endpoint.endpoint_id)
            .expect("query snapshot")
            .expect("snapshot exists");
        assert_eq!(loaded.snapshot_id, SnapshotId("snap-1".to_string()));
        assert_eq!(loaded.canonical_hash, "abc123");
    }

    #[test]
    fn observation_save_list_and_get_roundtrip() {
        use arx_core::ObservationOutcome;
        let store = SqliteStore::open(Path::new(":memory:")).expect("open memory db");
        store.migrate().expect("migrate");

        let endpoint = ApiEndpoint {
            endpoint_id: EndpointId("ep-cust".to_string()),
            service_name: "customer".to_string(),
            method: HttpMethod::Get,
            path_template: "/users".to_string(),
            base_url: "http://127.0.0.1:9001".to_string(),
            auth_profile: None,
            tags: BTreeMap::new(),
        };
        store
            .upsert_endpoint(&endpoint, 1000)
            .expect("upsert endpoint");

        let obs = ApiObservation {
            schema_version: 1,
            observation_id: "obs-1".to_string(),
            endpoint_id: endpoint.endpoint_id.clone(),
            service_name: "customer".to_string(),
            method: HttpMethod::Get,
            request_url_redacted: "http://127.0.0.1:9001/users".to_string(),
            request_profile: BTreeMap::new(),
            status_code: Some(200),
            content_type: Some("application/json".to_string()),
            sanitized_headers: BTreeMap::new(),
            body_json: Some(json!({"users": []})),
            body_truncated: false,
            latency_ms: 4,
            observed_at_ms: 2000,
            outcome: ObservationOutcome::Success,
            error_class: None,
            error_message: None,
        };
        store.save_observation(&obs).expect("save obs");

        let list = store
            .list_observations(Some(&endpoint.endpoint_id), 10)
            .expect("list obs");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].observation_id, "obs-1");

        let fetched = store
            .get_observation("obs-1")
            .expect("get obs")
            .expect("exists");
        assert_eq!(fetched.latency_ms, 4);
    }

    #[test]
    fn corrupt_field_usage_enum_returns_explicit_storage_error() {
        let store = SqliteStore::open(Path::new(":memory:")).expect("open memory db");
        store.migrate().expect("migrate");
        let endpoint = ApiEndpoint {
            endpoint_id: EndpointId("ep-edge".to_string()),
            service_name: "orders".to_string(),
            method: HttpMethod::Get,
            path_template: "/orders".to_string(),
            base_url: "https://api.example.com".to_string(),
            auth_profile: None,
            tags: BTreeMap::new(),
        };
        store.upsert_endpoint(&endpoint, 1000).expect("upsert");

        {
            let conn = store.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO field_usages (edge_id, consumer_id, endpoint_id, json_pointer, access_mode, source_evidence, last_seen_ms)
                 VALUES ('e1', 'c1', 'ep-edge', '/id', 'INVALID_MODE', 'ContractManifest', 1000)",
                [],
            )
            .expect("insert corrupt row");
        }

        let res = store.list_field_usages(&endpoint.endpoint_id);
        assert!(matches!(res, Err(ArxError::Storage(_))));
    }
}
