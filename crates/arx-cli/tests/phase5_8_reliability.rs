//! Phase 5.8 Concurrency, UUID Run ID, Idempotent Audit Outbox & V8 Migration Tests.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use serde_json::json;

use arx_core::{
    ApiEndpoint, ApiObservation, ArxConfig, ArxError, ArxResult, AuditEntry, AuditEntryInput,
    AuditSink, CriticalityTier, DependencyEntityKind, DependencyNode, EndpointId, HttpMethod,
    ObservationOutcome,
};
use arx_drift::{BehaviouralDriftEngine, FingerprintBuilder, ImpactAnalysisEngine};
use arx_store::{JsonlAuditSink, SqliteStore};

fn node(id: &str, kind: DependencyEntityKind, ep: Option<&str>) -> DependencyNode {
    DependencyNode {
        node_id: id.to_string(),
        kind,
        name: id.to_string(),
        criticality: CriticalityTier::P0,
        endpoint_id: ep.map(|s| EndpointId(s.to_string())),
        metadata: BTreeMap::new(),
        created_at_ms: 1000,
    }
}

#[test]
fn concurrent_same_timestamp_runs_have_unique_uuids_and_preserve_history() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p5_8_conc_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    let store = Arc::new(SqliteStore::open(&tmp_dir.join("arx.db")).unwrap());
    assert_eq!(store.migrate().unwrap(), 8);

    let ep = ApiEndpoint {
        endpoint_id: EndpointId("ep-conc".to_string()),
        service_name: "svc".to_string(),
        method: HttpMethod::Get,
        path_template: "/v1".to_string(),
        base_url: "https://api.example.com".to_string(),
        auth_profile: None,
        tags: BTreeMap::new(),
    };
    store.upsert_endpoint(&ep, 1000).unwrap();
    store
        .upsert_dependency_node(&node(
            "ep-conc",
            DependencyEntityKind::ExternalEndpoint,
            Some("ep-conc"),
        ))
        .unwrap();

    let obs1 = ApiObservation {
        schema_version: 1,
        observation_id: "o1".to_string(),
        endpoint_id: ep.endpoint_id.clone(),
        service_name: "svc".to_string(),
        method: HttpMethod::Get,
        request_url_redacted: "https://api.example.com/v1".to_string(),
        request_profile: BTreeMap::new(),
        status_code: Some(200),
        content_type: Some("application/json".to_string()),
        sanitized_headers: BTreeMap::new(),
        body_json: Some(json!({"name": "a"})),
        body_truncated: false,
        latency_ms: 5,
        observed_at_ms: 1000,
        outcome: ObservationOutcome::Success,
        error_class: None,
        error_message: None,
    };
    let obs2 = ApiObservation {
        observation_id: "o2".to_string(),
        body_json: Some(json!({"display_name": "a"})),
        observed_at_ms: 2000,
        ..obs1.clone()
    };
    let base_fp = FingerprintBuilder::from_observations(&ep.endpoint_id, &[obs1], 1000).unwrap();
    let cand_fp = FingerprintBuilder::from_observations(&ep.endpoint_id, &[obs2], 2000).unwrap();
    let report = Arc::new(BehaviouralDriftEngine::analyze_fingerprints(
        &base_fp,
        &cand_fp,
        &[],
        2000,
    ));
    let nodes = Arc::new(store.list_dependency_nodes().unwrap());
    let edges = Arc::new(store.list_dependency_edges().unwrap());

    let run_ids = Arc::new(Mutex::new(BTreeSet::new()));
    std::thread::scope(|s| {
        for _ in 0..24 {
            let st = Arc::clone(&store);
            let rpt = Arc::clone(&report);
            let ns = Arc::clone(&nodes);
            let es = Arc::clone(&edges);
            let ids = Arc::clone(&run_ids);
            s.spawn(move || {
                // Force exact same now_ms across all 24 threads.
                let run = ImpactAnalysisEngine::analyze(&rpt, &ns, &es, None, 7777);
                let snap = ImpactAnalysisEngine::build_snapshot(&run.run_id, &rpt, &ns, &es, None)
                    .unwrap();
                st.save_impact_run_with_snapshot_audited(
                    &run,
                    &snap,
                    &AuditEntryInput {
                        actor: "thread".to_string(),
                        action: "IMPACT".to_string(),
                        resource_id: run.run_id.clone(),
                        payload: json!({}),
                    },
                    7777,
                )
                .unwrap();
                ids.lock().unwrap().insert(run.run_id);
            });
        }
    });

    assert_eq!(run_ids.lock().unwrap().len(), 24);
    let hist = store.list_impact_runs(Some(&ep.endpoint_id), 50).unwrap();
    assert_eq!(hist.len(), 24);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn outbox_idempotent_crash_recovery_concurrent_flush_and_dead_letter() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p5_8_obx_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        ..ArxConfig::default()
    };
    let store = Arc::new(SqliteStore::open(&cfg.db_path).unwrap());
    store.migrate().unwrap();
    let sink = Arc::new(JsonlAuditSink::open(&cfg.audit_dir.join("arx-audit.jsonl")).unwrap());

    // 1. Enqueue 4 entries and flush concurrently from 4 threads.
    for i in 0..4 {
        store
            .upsert_dependency_node_audited(
                &node(&format!("n-{i}"), DependencyEntityKind::AppComponent, None),
                &AuditEntryInput {
                    actor: "cli".to_string(),
                    action: "REG".to_string(),
                    resource_id: format!("n-{i}"),
                    payload: json!({"i": i}),
                },
                1000 + i,
            )
            .unwrap();
    }

    std::thread::scope(|s| {
        for _ in 0..4 {
            let st = Arc::clone(&store);
            let sk = Arc::clone(&sink);
            s.spawn(move || {
                let _ = st.flush_audit_outbox(sk.as_ref(), 2000);
            });
        }
    });

    assert_eq!(store.pending_audit_outbox_count().unwrap(), 0);
    assert_eq!(sink.verify_chain().unwrap(), 4);

    // 2. Simulate crash AFTER JSONL append BEFORE marking DELIVERED:
    // Calling append_idempotent again with the same outbox_id must NOT duplicate the JSONL line.
    let rows = store.list_audit_outbox(Some("DELIVERED")).unwrap();
    let existing_obx_id = &rows[0].0;
    sink.append_idempotent(
        existing_obx_id,
        AuditEntryInput {
            actor: "cli".to_string(),
            action: "REG".to_string(),
            resource_id: "n-0".to_string(),
            payload: json!({"i": 0}),
        },
    )
    .unwrap();
    assert_eq!(sink.verify_chain().unwrap(), 4); // Still 4 entries!

    // 3. Simulate persistent sink failure -> transitions to DEAD_LETTER after 5 attempts.
    struct AlwaysFailSink;
    impl AuditSink for AlwaysFailSink {
        fn append(&self, _entry: AuditEntryInput) -> ArxResult<AuditEntry> {
            Err(ArxError::Audit("permanent sink failure".to_string()))
        }
    }

    store
        .upsert_dependency_node_audited(
            &node("n-dead", DependencyEntityKind::AppComponent, None),
            &AuditEntryInput {
                actor: "cli".to_string(),
                action: "REG".to_string(),
                resource_id: "n-dead".to_string(),
                payload: json!({}),
            },
            3000,
        )
        .unwrap();

    let fail_sink = AlwaysFailSink;
    for attempt in 1..=5 {
        assert!(store
            .flush_audit_outbox(&fail_sink, 3000 + attempt)
            .is_err());
    }
    let dead = store.list_audit_outbox(Some("DEAD_LETTER")).unwrap();
    assert_eq!(dead.len(), 1);
    assert_eq!(dead[0].2, 5);
    assert!(dead[0].3.is_some());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
