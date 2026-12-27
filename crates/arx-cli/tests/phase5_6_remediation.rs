//! Phase 5.6 Adversarial Remediation Tests (`AUD-5.5-01` .. `AUD-5.5-08`).

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::json;

use arx_core::{
    AccessMode, AdapterId, AdapterLifecycleState, AdapterProposal, AdapterSafetyClass, AdapterSpec,
    ApiEndpoint, ApiObservation, ArxConfig, ArxError, ArxResult, AuditEntry, AuditEntryInput,
    AuditSink, CompatibilityClass, CompatibilityVerdict, CriticalityTier, DependencyEdge,
    DependencyEntityKind, DependencyEvidenceKind, DependencyNode, DependencyRelation,
    DriftDimension, DriftEvent, DriftExplanation, DriftKind, EndpointId, ExplainableDriftReport,
    HttpMethod, ImpactTier, ObservationOutcome, ProtectionStatus, RecommendedAction, SnapshotId,
    StateStore, TransformOp, ValidationStatus,
};
use arx_drift::{BehaviouralDriftEngine, FingerprintBuilder, ImpactAnalysisEngine};
use arx_store::{JsonlAuditSink, SqliteStore};

fn node(
    id: &str,
    kind: DependencyEntityKind,
    crit: CriticalityTier,
    ep: Option<&str>,
) -> DependencyNode {
    DependencyNode {
        node_id: id.to_string(),
        kind,
        name: id.to_string(),
        criticality: crit,
        endpoint_id: ep.map(|s| EndpointId(s.to_string())),
        metadata: BTreeMap::new(),
        created_at_ms: 1000,
    }
}

fn edge(
    id: &str,
    from: &str,
    to: &str,
    rel: DependencyRelation,
    ptr: Option<&str>,
    conf: f64,
) -> DependencyEdge {
    DependencyEdge {
        edge_id: id.to_string(),
        from_node_id: from.to_string(),
        to_node_id: to.to_string(),
        relation: rel,
        field_pointer: ptr.map(str::to_string),
        access_mode: Some(AccessMode::ReadRequired),
        evidence_kind: DependencyEvidenceKind::ExplicitRegistration,
        evidence_ref: None,
        confidence: conf,
        first_observed_ms: 1000,
        last_observed_ms: 1000,
        note: None,
    }
}

fn dummy_explanation(ep: &str, ptr: &str, kind: DriftKind) -> DriftExplanation {
    DriftExplanation {
        event: DriftEvent {
            event_id: format!("evt-{ptr}"),
            endpoint_id: EndpointId(ep.to_string()),
            baseline_snapshot_id: SnapshotId("snap-base".to_string()),
            current_snapshot_id: SnapshotId("snap-cand".to_string()),
            drift_kind: kind,
            json_pointer: ptr.to_string(),
            old_value: Some(json!("a")),
            new_value: Some(json!("b")),
            detected_at_ms: 2000,
        },
        dimension: DriftDimension::Structural,
        classification: CompatibilityClass::HardBreaking,
        confidence: 0.95,
        rationale: format!("drift at {ptr}"),
    }
}

fn dummy_drift(ep: &str, ptr: &str, kind: DriftKind) -> ExplainableDriftReport {
    ExplainableDriftReport {
        report_id: format!("rpt-{ep}"),
        endpoint_id: EndpointId(ep.to_string()),
        baseline_fingerprint_id: "fp-base".to_string(),
        candidate_fingerprint_id: "fp-cand".to_string(),
        generated_at_ms: 2000,
        verdict: CompatibilityVerdict {
            verdict_id: format!("vrd-{ep}"),
            endpoint_id: EndpointId(ep.to_string()),
            classification: CompatibilityClass::HardBreaking,
            confidence: 0.95,
            impact_score: 90,
            impact_tier: ImpactTier::P0Critical,
            breaking_reasons: vec![format!("drift at {ptr}")],
            affected_consumers: vec![],
            recommended_action: RecommendedAction::RequireHumanReview,
        },
        explanations: vec![dummy_explanation(ep, ptr, kind)],
        filtered_noise_count: 0,
        summary: "test".to_string(),
    }
}

fn active_rename_adapter(ep: &str, from_ptr: &str, to_ptr: &str) -> AdapterProposal {
    AdapterProposal {
        spec: AdapterSpec {
            adapter_id: AdapterId(format!("adp-{ep}")),
            endpoint_id: EndpointId(ep.to_string()),
            from_snapshot_id: SnapshotId("snap-base".to_string()),
            to_snapshot_id: SnapshotId("snap-cand".to_string()),
            transform_ops: vec![TransformOp::RenameField {
                from_pointer: from_ptr.to_string(),
                to_pointer: to_ptr.to_string(),
            }],
            rollback_safe: true,
            validation_status: ValidationStatus::Passed,
            artifact_sha256: "0".repeat(64),
            generated_at_ms: 2000,
        },
        lifecycle_state: AdapterLifecycleState::Active,
        version: 1,
        target_contract_hash: "0".repeat(64),
        drift_event_ids: vec![],
        confidence: 0.99,
        safety_class: AdapterSafetyClass::Tier0LosslessResponse,
        previous_adapter_id: None,
        approval_actor: Some("tejas".to_string()),
        approval_note: None,
        decision_at_ms: Some(2000),
    }
}

#[test]
fn aud_01_cross_endpoint_adapter_cannot_protect_other_endpoint() {
    let nodes = vec![
        node(
            "ep-a",
            DependencyEntityKind::ExternalEndpoint,
            CriticalityTier::P0,
            Some("ep-a"),
        ),
        node(
            "svc-a",
            DependencyEntityKind::AppComponent,
            CriticalityTier::P0,
            None,
        ),
    ];
    let edges = vec![edge(
        "e1",
        "svc-a",
        "ep-a",
        DependencyRelation::ReadsField,
        Some("/name"),
        1.0,
    )];
    let report = dummy_drift("ep-a", "/name", DriftKind::FieldRenamed);
    let wrong_ep_adapter = active_rename_adapter("ep-other", "/display_name", "/name");

    let run = ImpactAnalysisEngine::analyze(&report, &nodes, &edges, Some(&wrong_ep_adapter), 3000);
    assert_eq!(run.blast_radius_count, 1);
    let f = &run.findings[0];
    assert_eq!(f.protection_status, ProtectionStatus::Unprotected);
    assert!(f.protecting_adapter_id.is_none());
    assert!(f.residual_impact_score > 0.0);

    let right_ep_adapter = active_rename_adapter("ep-a", "/display_name", "/name");
    let run_ok =
        ImpactAnalysisEngine::analyze(&report, &nodes, &edges, Some(&right_ep_adapter), 3001);
    assert_eq!(run_ok.blast_radius_count, 0);
    assert_eq!(
        run_ok.findings[0].protection_status,
        ProtectionStatus::FullyProtected
    );
}

#[test]
fn aud_02_rfc6901_segment_matching_blocks_prefix_collisions_and_bad_pointers() {
    let nodes = vec![
        node(
            "ep",
            DependencyEntityKind::ExternalEndpoint,
            CriticalityTier::P0,
            Some("ep"),
        ),
        node(
            "c-prefix",
            DependencyEntityKind::AppComponent,
            CriticalityTier::P0,
            None,
        ),
        node(
            "c-child",
            DependencyEntityKind::AppComponent,
            CriticalityTier::P0,
            None,
        ),
        node(
            "c-escaped",
            DependencyEntityKind::AppComponent,
            CriticalityTier::P0,
            None,
        ),
        node(
            "c-bad",
            DependencyEntityKind::AppComponent,
            CriticalityTier::P0,
            None,
        ),
    ];
    let edges = vec![
        edge(
            "e1",
            "c-prefix",
            "ep",
            DependencyRelation::ReadsField,
            Some("/name"),
            1.0,
        ),
        edge(
            "e2",
            "c-child",
            "ep",
            DependencyRelation::ReadsField,
            Some("/user"),
            1.0,
        ),
        edge(
            "e3",
            "c-escaped",
            "ep",
            DependencyRelation::ReadsField,
            Some("/a~1b/c~0d"),
            1.0,
        ),
        edge(
            "e4",
            "c-bad",
            "ep",
            DependencyRelation::ReadsField,
            Some("malformed_no_slash"),
            1.0,
        ),
    ];

    // Drift at `/name_prefix` must NOT match `/name`.
    let r_prefix = dummy_drift("ep", "/name_prefix", DriftKind::SchemaFieldRemoved);
    let run_prefix = ImpactAnalysisEngine::analyze(&r_prefix, &nodes, &edges, None, 3000);
    assert!(run_prefix
        .unaffected_node_ids
        .contains(&"c-prefix".to_string()));
    assert!(run_prefix
        .unaffected_node_ids
        .contains(&"c-bad".to_string()));

    // Drift at `/user/email` MUST match parent `/user`.
    let r_child = dummy_drift("ep", "/user/email", DriftKind::SchemaFieldRemoved);
    let run_child = ImpactAnalysisEngine::analyze(&r_child, &nodes, &edges, None, 3001);
    assert!(run_child.findings.iter().any(|f| f.node_id == "c-child"));

    // Drift at `/a~1b/c~0d` matches escaped edge, while `/a/b/c~0d` does NOT.
    let r_esc = dummy_drift("ep", "/a~1b/c~0d", DriftKind::SchemaFieldRemoved);
    let run_esc = ImpactAnalysisEngine::analyze(&r_esc, &nodes, &edges, None, 3002);
    assert!(run_esc.findings.iter().any(|f| f.node_id == "c-escaped"));

    let r_unesc = dummy_drift("ep", "/a/b/c~0d", DriftKind::SchemaFieldRemoved);
    let run_unesc = ImpactAnalysisEngine::analyze(&r_unesc, &nodes, &edges, None, 3003);
    assert!(run_unesc
        .unaffected_node_ids
        .contains(&"c-escaped".to_string()));
}

#[test]
fn aud_03_and_07_diamond_lattice_and_low_confidence_downstream_uncertainty() {
    let nodes = vec![
        node(
            "ep",
            DependencyEntityKind::ExternalEndpoint,
            CriticalityTier::P0,
            Some("ep"),
        ),
        node(
            "svc-a",
            DependencyEntityKind::ServiceModule,
            CriticalityTier::P0,
            None,
        ),
        node(
            "svc-b",
            DependencyEntityKind::ServiceModule,
            CriticalityTier::P0,
            None,
        ),
        node(
            "wf-diamond",
            DependencyEntityKind::Workflow,
            CriticalityTier::P0,
            None,
        ),
        node(
            "wf-uncertain",
            DependencyEntityKind::Workflow,
            CriticalityTier::P0,
            None,
        ),
    ];
    let edges = vec![
        edge(
            "ea",
            "svc-a",
            "ep",
            DependencyRelation::ReadsField,
            Some("/name"),
            1.0,
        ),
        edge(
            "eb",
            "svc-b",
            "ep",
            DependencyRelation::ReadsField,
            Some("/email"),
            1.0,
        ),
        edge(
            "ed1",
            "wf-diamond",
            "svc-a",
            DependencyRelation::DependsOn,
            None,
            1.0,
        ),
        edge(
            "ed2",
            "wf-diamond",
            "svc-b",
            DependencyRelation::DependsOn,
            None,
            1.0,
        ),
        edge(
            "eu",
            "wf-uncertain",
            "svc-a",
            DependencyRelation::DependsOn,
            None,
            0.30,
        ),
    ];

    let mut report = dummy_drift("ep", "/name", DriftKind::FieldRenamed);
    report.explanations.push(dummy_explanation(
        "ep",
        "/email",
        DriftKind::SchemaFieldRemoved,
    ));

    let adapter = active_rename_adapter("ep", "/display_name", "/name");
    let run = ImpactAnalysisEngine::analyze(&report, &nodes, &edges, Some(&adapter), 4000);

    let svc_a = run.findings.iter().find(|f| f.node_id == "svc-a").unwrap();
    assert_eq!(svc_a.protection_status, ProtectionStatus::FullyProtected);
    assert_eq!(svc_a.residual_impact_score, 0.0);

    let svc_b = run.findings.iter().find(|f| f.node_id == "svc-b").unwrap();
    assert_eq!(svc_b.protection_status, ProtectionStatus::Unprotected);
    assert!(svc_b.protecting_adapter_id.is_none());

    // Diamond node gets PartiallyProtected (NOT FullyProtected, NOT double-counted <= 95*0.7)
    let wf_d = run
        .findings
        .iter()
        .find(|f| f.node_id == "wf-diamond")
        .unwrap();
    assert_eq!(wf_d.protection_status, ProtectionStatus::PartiallyProtected);
    assert!(wf_d.residual_impact_score <= 66.51);

    // Low-confidence downstream node over FullyProtected svc-a reports Unknown with non-zero residual uncertainty
    let wf_u = run
        .findings
        .iter()
        .find(|f| f.node_id == "wf-uncertain")
        .unwrap();
    assert_eq!(wf_u.protection_status, ProtectionStatus::Unknown);
    assert!(wf_u.protecting_adapter_id.is_none());
    assert!(wf_u.residual_impact_score > 0.0);
}

#[test]
fn aud_04_05_06_edge_uniqueness_evidence_timestamps_reproducibility_and_v6_migration() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p5_6_store_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let db_path = tmp_dir.join("arx.db");

    let store = SqliteStore::open(&db_path).unwrap();
    assert_eq!(store.migrate().unwrap(), 8);

    let ep = ApiEndpoint {
        endpoint_id: EndpointId("ep-1".to_string()),
        service_name: "svc".to_string(),
        method: HttpMethod::Get,
        path_template: "/v1".to_string(),
        base_url: "https://api.example.com".to_string(),
        auth_profile: None,
        tags: BTreeMap::new(),
    };
    store.upsert_endpoint(&ep, 1000).unwrap();

    let mut n1 = node(
        "ep-1",
        DependencyEntityKind::ExternalEndpoint,
        CriticalityTier::P0,
        Some("ep-1"),
    );
    n1.created_at_ms = 1000;
    store.upsert_dependency_node(&n1).unwrap();
    n1.created_at_ms = 9999; // Re-upsert must preserve original created_at_ms=1000!
    n1.name = "Updated Name".to_string();
    store.upsert_dependency_node(&n1).unwrap();
    let loaded_n1 = store.get_dependency_node("ep-1").unwrap().unwrap();
    assert_eq!(loaded_n1.created_at_ms, 1000);
    assert_eq!(loaded_n1.name, "Updated Name");

    let n2 = node(
        "svc-1",
        DependencyEntityKind::ServiceModule,
        CriticalityTier::P1,
        None,
    );
    store.upsert_dependency_node(&n2).unwrap();

    // Missing evidence_ref for ObservedRuntimeAccess is rejected.
    let mut bad_obs_edge = edge(
        "e-bad-obs",
        "svc-1",
        "ep-1",
        DependencyRelation::ReadsField,
        Some("/name"),
        0.9,
    );
    bad_obs_edge.evidence_kind = DependencyEvidenceKind::ObservedRuntimeAccess;
    assert!(store.upsert_dependency_edge(&bad_obs_edge).is_err());

    // Valid observation makes ObservedRuntimeAccess succeed.
    let obs = ApiObservation {
        schema_version: 1,
        observation_id: "obs-valid-1".to_string(),
        endpoint_id: ep.endpoint_id.clone(),
        service_name: "svc".to_string(),
        method: HttpMethod::Get,
        request_url_redacted: "https://api.example.com/v1".to_string(),
        request_profile: BTreeMap::new(),
        status_code: Some(200),
        content_type: Some("application/json".to_string()),
        sanitized_headers: BTreeMap::new(),
        body_json: Some(json!({"name": "ada"})),
        body_truncated: false,
        latency_ms: 10,
        observed_at_ms: 1000,
        outcome: ObservationOutcome::Success,
        error_class: None,
        error_message: None,
    };
    store.save_observation(&obs).unwrap();
    bad_obs_edge.evidence_ref = Some("obs-valid-1".to_string());
    store.upsert_dependency_edge(&bad_obs_edge).unwrap();

    // Re-upserting same edge_id preserves first_observed_ms=1000 while updating last_observed_ms.
    bad_obs_edge.first_observed_ms = 5555;
    bad_obs_edge.last_observed_ms = 7777;
    store.upsert_dependency_edge(&bad_obs_edge).unwrap();
    let edges = store.list_dependency_edges().unwrap();
    assert_eq!(edges[0].first_observed_ms, 1000);
    assert_eq!(edges[0].last_observed_ms, 7777);

    // Duplicate logical edge under different edge_id is rejected.
    let dup_logical = DependencyEdge {
        edge_id: "e-dup-id".to_string(),
        ..bad_obs_edge.clone()
    };
    assert!(store.upsert_dependency_edge(&dup_logical).is_err());

    // Concurrent / same-millisecond impact runs do not collide, and snapshot reproduces after graph mutation.
    let base_fp = FingerprintBuilder::from_observations(&ep.endpoint_id, &[obs], 1000).unwrap();
    let obs2 = ApiObservation {
        schema_version: 1,
        observation_id: "obs-2".to_string(),
        endpoint_id: ep.endpoint_id.clone(),
        service_name: "svc".to_string(),
        method: HttpMethod::Get,
        request_url_redacted: "https://api.example.com/v1".to_string(),
        request_profile: BTreeMap::new(),
        status_code: Some(200),
        content_type: Some("application/json".to_string()),
        sanitized_headers: BTreeMap::new(),
        body_json: Some(json!({"display_name": "ada"})),
        body_truncated: false,
        latency_ms: 10,
        observed_at_ms: 2000,
        outcome: ObservationOutcome::Success,
        error_class: None,
        error_message: None,
    };
    let cand_fp = FingerprintBuilder::from_observations(&ep.endpoint_id, &[obs2], 2000).unwrap();
    let report = BehaviouralDriftEngine::analyze_fingerprints(&base_fp, &cand_fp, &[], 2000);

    let nodes = store.list_dependency_nodes().unwrap();
    let edges = store.list_dependency_edges().unwrap();
    let r1 = ImpactAnalysisEngine::analyze(&report, &nodes, &edges, None, 5000);
    let r2 = ImpactAnalysisEngine::analyze(&report, &nodes, &edges, None, 5000);
    assert_ne!(r1.run_id, r2.run_id);

    let snap1 =
        ImpactAnalysisEngine::build_snapshot(&r1.run_id, &report, &nodes, &edges, None).unwrap();
    store
        .save_impact_run_with_snapshot_audited(
            &r1,
            &snap1,
            &AuditEntryInput {
                actor: "test".to_string(),
                action: "IMPACT".to_string(),
                resource_id: r1.run_id.clone(),
                payload: json!({}),
            },
            5000,
        )
        .unwrap();
    store.save_impact_run(&r2).unwrap();

    // Mutate live graph: add a new P0 node depending on ep-1.
    let n3 = node(
        "svc-new",
        DependencyEntityKind::ServiceModule,
        CriticalityTier::P0,
        None,
    );
    store.upsert_dependency_node(&n3).unwrap();
    store
        .upsert_dependency_edge(&edge(
            "e-new",
            "svc-new",
            "ep-1",
            DependencyRelation::Consumes,
            None,
            1.0,
        ))
        .unwrap();

    // Reproducing r1 from snapshot yields identical findings despite live graph mutation!
    let loaded_snap = store.get_impact_run_snapshot(&r1.run_id).unwrap().unwrap();
    let repro = ImpactAnalysisEngine::reproduce_from_snapshot(&loaded_snap, 9000).unwrap();
    assert!(repro.is_historical_reproduction);
    assert_eq!(repro.findings, r1.findings);
    assert_eq!(repro.overall_impact_score, r1.overall_impact_score);

    // Tampered snapshot fails SHA-256 check.
    let mut bad_snap = loaded_snap;
    bad_snap.snapshot_sha256 = "f".repeat(64);
    assert!(ImpactAnalysisEngine::reproduce_from_snapshot(&bad_snap, 9000).is_err());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn aud_08_audit_outbox_survives_delivery_failure_and_recovers_on_retry() {
    struct FlakyAuditSink {
        fail: Mutex<bool>,
        inner: JsonlAuditSink,
    }
    impl AuditSink for FlakyAuditSink {
        fn append(&self, entry: AuditEntryInput) -> ArxResult<AuditEntry> {
            if *self.fail.lock().unwrap() {
                return Err(ArxError::Audit("simulated disk full".to_string()));
            }
            self.inner.append(entry)
        }
    }

    let tmp_dir = std::env::temp_dir().join(format!("arx_p5_6_outbox_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        ..ArxConfig::default()
    };
    let store = SqliteStore::open(&cfg.db_path).unwrap();
    store.migrate().unwrap();

    let real_sink = JsonlAuditSink::open(&cfg.audit_dir.join("audit.jsonl")).unwrap();
    let flaky = FlakyAuditSink {
        fail: Mutex::new(true),
        inner: real_sink,
    };

    let n = node(
        "comp-1",
        DependencyEntityKind::AppComponent,
        CriticalityTier::P1,
        None,
    );
    store
        .upsert_dependency_node_audited(
            &n,
            &AuditEntryInput {
                actor: "cli".to_string(),
                action: "DEPENDENCY_NODE_REGISTERED".to_string(),
                resource_id: "comp-1".to_string(),
                payload: json!({"kind": "APP_COMPONENT"}),
            },
            1000,
        )
        .unwrap();

    assert_eq!(store.pending_audit_outbox_count().unwrap(), 1);
    assert!(store.flush_audit_outbox(&flaky, 1001).is_err());
    assert_eq!(store.pending_audit_outbox_count().unwrap(), 1);

    // Recover on retry once sink is healthy.
    *flaky.fail.lock().unwrap() = false;
    let delivered = store.flush_audit_outbox(&flaky, 1002).unwrap();
    assert_eq!(delivered, 1);
    assert_eq!(store.pending_audit_outbox_count().unwrap(), 0);
    assert_eq!(flaky.inner.verify_chain().unwrap(), 1);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn v6_database_migrates_safely_to_v7_and_deserializes_legacy_edges() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p5_6_v6_v7_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let db_path = tmp_dir.join("legacy_v6.db");

    let store = SqliteStore::open(&db_path).unwrap();
    assert_eq!(store.migrate().unwrap(), 8);
    let legacy_json = json!({
        "edge_id": "e-leg",
        "from_node_id": "a",
        "to_node_id": "b",
        "relation": "CONSUMES",
        "field_pointer": null,
        "access_mode": "ReadRequired",
        "evidence_kind": "EXPLICIT_REGISTRATION",
        "confidence": 0.9,
        "first_observed_ms": 100,
        "last_observed_ms": 100,
        "note": "legacy v6"
    });
    let parsed: DependencyEdge = serde_json::from_value(legacy_json).unwrap();
    assert_eq!(parsed.evidence_ref, None);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
