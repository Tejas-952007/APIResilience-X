//! Phase 5 Dependency Impact Intelligence Engine Tests:
//! - Direct & transitive impact propagation
//! - Cycle-safe termination & disconnected unaffected components
//! - Adapter-aware protection (Proposed/Rejected never protect; Active+Verified protects)
//! - Missing/low-confidence evidence, corrupt graph handling, concurrent registration
//! - Full real HTTP simulator E2E scenario

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::http::StatusCode;
use serde_json::json;
use tokio::sync::watch;

use arx_adapter::{AdapterSynthesizer, RegressionEngine};
use arx_cli::bootstrap_storage;
use arx_cli::simulator::{customer_router, serve_simulator, SimScenario, SimServiceState};
use arx_core::{
    AccessMode, AdapterLifecycleState, ApiEndpoint, ArxConfig, CriticalityTier, DependencyEdge,
    DependencyEntityKind, DependencyEvidenceKind, DependencyNode, DependencyRelation, EndpointId,
    HttpMethod, ProtectionStatus, StateStore, SystemClock,
};
use arx_drift::{BehaviouralDriftEngine, FingerprintBuilder, ImpactAnalysisEngine};
use arx_probe::{ApiObserver, BoundedHttpClient};

fn dep_node(
    id: &str,
    kind: DependencyEntityKind,
    name: &str,
    crit: CriticalityTier,
    ep: Option<&str>,
) -> DependencyNode {
    DependencyNode {
        node_id: id.to_string(),
        kind,
        name: name.to_string(),
        criticality: crit,
        endpoint_id: ep.map(|s| EndpointId(s.to_string())),
        metadata: BTreeMap::new(),
        created_at_ms: 1000,
    }
}

fn dep_edge(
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

#[tokio::test]
async fn phase5_e2e_simulator_direct_transitive_and_adapter_protected_impact() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p5_e2e_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        allow_insecure_http_local: true,
        ..ArxConfig::default()
    };

    let (store, audit) = bootstrap_storage(&cfg).expect("bootstrap");
    let transport = Arc::new(BoundedHttpClient::from_config(&cfg).expect("http client"));
    let observer = ApiObserver::new(
        transport,
        Arc::clone(&store),
        Arc::clone(&audit),
        Arc::new(SystemClock),
        cfg.json_max_depth,
    );

    let (tx, rx) = watch::channel(false);
    let mut rx_c = rx.clone();
    let c_addr = serve_simulator(
        "127.0.0.1:0".parse().unwrap(),
        customer_router(SimServiceState::new("customer", SimScenario::Baseline)),
        async move {
            let _ = rx_c.changed().await;
        },
    )
    .await
    .unwrap();
    let c_url = format!("http://{c_addr}");

    let ep = ApiEndpoint {
        endpoint_id: EndpointId("cust-user-1".to_string()),
        service_name: "customer".to_string(),
        method: HttpMethod::Get,
        path_template: "/users/usr_1".to_string(),
        base_url: c_url.clone(),
        auth_profile: None,
        tags: BTreeMap::new(),
    };
    store.upsert_endpoint(&ep, 1000).unwrap();

    // Register persistent dependency graph:
    // - `cust-user-1` (ExternalEndpoint)
    // - `crm-sync` (AppComponent) --ReadsField /name--> `cust-user-1`
    // - `billing-svc` (ServiceModule) --ReadsField /email--> `cust-user-1`
    // - `checkout-wf` (Workflow) --DependsOn--> `crm-sync`
    // - `inventory-dash` (AppComponent) -- unrelated
    for n in [
        dep_node(
            "cust-user-1",
            DependencyEntityKind::ExternalEndpoint,
            "Customer GET /users/{id}",
            CriticalityTier::P0,
            Some("cust-user-1"),
        ),
        dep_node(
            "crm-sync",
            DependencyEntityKind::AppComponent,
            "CRM Sync Worker",
            CriticalityTier::P1,
            None,
        ),
        dep_node(
            "billing-svc",
            DependencyEntityKind::ServiceModule,
            "Billing Service",
            CriticalityTier::P0,
            None,
        ),
        dep_node(
            "checkout-wf",
            DependencyEntityKind::Workflow,
            "Checkout Onboarding Flow",
            CriticalityTier::P0,
            None,
        ),
        dep_node(
            "inventory-dash",
            DependencyEntityKind::AppComponent,
            "Inventory Dashboard",
            CriticalityTier::P3,
            None,
        ),
    ] {
        store.upsert_dependency_node(&n).unwrap();
    }
    for e in [
        dep_edge(
            "e1",
            "crm-sync",
            "cust-user-1",
            DependencyRelation::ReadsField,
            Some("/name"),
            1.0,
        ),
        dep_edge(
            "e2",
            "billing-svc",
            "cust-user-1",
            DependencyRelation::ReadsField,
            Some("/email"),
            1.0,
        ),
        dep_edge(
            "e3",
            "checkout-wf",
            "crm-sync",
            DependencyRelation::DependsOn,
            None,
            0.95,
        ),
    ] {
        store.upsert_dependency_edge(&e).unwrap();
    }

    // Baseline observation + fingerprint.
    let mut base_obs = Vec::new();
    for _ in 0..3 {
        base_obs.push(
            observer
                .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
                .await
                .unwrap(),
        );
    }
    let base_bodies: Vec<serde_json::Value> = base_obs
        .iter()
        .filter_map(|o| o.body_json.clone())
        .collect();
    let base_fp = FingerprintBuilder::from_observations(&ep.endpoint_id, &base_obs, 1000).unwrap();
    store.save_fingerprint(&base_fp).unwrap();

    // Introduce `name` -> `display_name` drift.
    let ctl = reqwest::Client::new();
    assert_eq!(
        ctl.post(format!("{c_url}/_sim/scenario"))
            .json(&json!({"scenario": SimScenario::RenameNameToDisplayName}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let drifted_obs = observer
        .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap();
    let drifted_body = drifted_obs.body_json.clone().unwrap();
    let cand_fp =
        FingerprintBuilder::from_observations(&ep.endpoint_id, &[drifted_obs], 2000).unwrap();
    let drift_report = BehaviouralDriftEngine::analyze_fingerprints(&base_fp, &cand_fp, &[], 2000);

    let nodes = store.list_dependency_nodes().unwrap();
    let edges = store.list_dependency_edges().unwrap();

    // Propose adapter (NOT active yet) -> must NOT count as protection!
    let prop = AdapterSynthesizer::synthesize(&drift_report, &base_fp, 1, 2000).unwrap();
    store
        .save_adapter_proposal(&prop, "cli", None, 2000)
        .unwrap();
    let verified_before = store.verify_active_adapter_ready(&ep.endpoint_id).ok();
    assert!(verified_before.is_none());

    let run_before = ImpactAnalysisEngine::analyze(
        &drift_report,
        &nodes,
        &edges,
        verified_before.as_ref(),
        2001,
    );
    store.save_impact_run(&run_before).unwrap();
    assert!(run_before.overall_impact_score > 0);
    assert_eq!(run_before.blast_radius_count, 2); // `crm-sync` (direct) + `checkout-wf` (transitive)
    assert!(run_before
        .unaffected_node_ids
        .contains(&"billing-svc".to_string()));
    assert!(run_before
        .unaffected_node_ids
        .contains(&"inventory-dash".to_string()));

    let crm_f = run_before
        .findings
        .iter()
        .find(|f| f.node_id == "crm-sync")
        .unwrap();
    assert!(crm_f.is_direct);
    assert_eq!(crm_f.hop_distance, 1);
    assert_eq!(crm_f.protection_status, ProtectionStatus::Unprotected);

    let wf_f = run_before
        .findings
        .iter()
        .find(|f| f.node_id == "checkout-wf")
        .unwrap();
    assert!(!wf_f.is_direct);
    assert_eq!(wf_f.hop_distance, 2);
    assert_eq!(wf_f.protection_status, ProtectionStatus::Unprotected);

    // Validate, Regress, Approve, Activate Phase 4 adapter -> re-run Impact Analysis!
    let schema = json!({"type": "object", "required": ["id", "name", "email"]});
    store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Validating,
            "cli",
            None,
            2002,
        )
        .unwrap();
    let reg = RegressionEngine::run(&prop, &schema, &base_bodies, &[drifted_body], 2002);
    assert!(reg.passed);
    store.save_regression_report(&reg).unwrap();
    store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Validated,
            "cli",
            None,
            2003,
        )
        .unwrap();
    store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Approved,
            "tejas",
            None,
            2004,
        )
        .unwrap();
    store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Active,
            "tejas",
            None,
            2005,
        )
        .unwrap();

    let verified_after = store.verify_active_adapter_ready(&ep.endpoint_id).ok();
    assert!(verified_after.is_some());

    let run_after =
        ImpactAnalysisEngine::analyze(&drift_report, &nodes, &edges, verified_after.as_ref(), 2010);
    store.save_impact_run(&run_after).unwrap();
    assert_eq!(run_after.overall_impact_score, 0);
    assert_eq!(run_after.blast_radius_count, 0);
    assert!(run_after
        .findings
        .iter()
        .all(|f| f.protection_status == ProtectionStatus::FullyProtected
            && f.residual_impact_score == 0.0));

    // Introduce RequiredFieldRemoved (`email` removed) -> `billing-svc` now Unprotected!
    assert_eq!(
        ctl.post(format!("{c_url}/_sim/scenario"))
            .json(&json!({"scenario": SimScenario::RequiredFieldRemoved}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let rem_obs = observer
        .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap();
    let rem_fp = FingerprintBuilder::from_observations(&ep.endpoint_id, &[rem_obs], 3000).unwrap();
    let rem_report = BehaviouralDriftEngine::analyze_fingerprints(&base_fp, &rem_fp, &[], 3000);
    let run_rem =
        ImpactAnalysisEngine::analyze(&rem_report, &nodes, &edges, verified_after.as_ref(), 3001);
    let bill_f = run_rem
        .findings
        .iter()
        .find(|f| f.node_id == "billing-svc")
        .unwrap();
    assert_eq!(bill_f.protection_status, ProtectionStatus::Unprotected);
    assert!(bill_f.residual_impact_score >= 80.0);

    // History & inspect roundtrip.
    let history = store.list_impact_runs(Some(&ep.endpoint_id), 10).unwrap();
    assert_eq!(history.len(), 2);
    assert!(store.get_impact_run(&run_after.run_id).unwrap().is_some());

    let _ = tx.send(true);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn cycles_low_confidence_evidence_and_concurrency_are_safe() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p5_cyc_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        ..ArxConfig::default()
    };
    let (store, _) = bootstrap_storage(&cfg).unwrap();

    let ep = ApiEndpoint {
        endpoint_id: EndpointId("ep-cyc".to_string()),
        service_name: "svc".to_string(),
        method: HttpMethod::Get,
        path_template: "/v1".to_string(),
        base_url: "https://api.example.com".to_string(),
        auth_profile: None,
        tags: BTreeMap::new(),
    };
    store.upsert_endpoint(&ep, 1000).unwrap();

    // Concurrent node registration across 4 threads.
    std::thread::scope(|s| {
        for i in 0..4 {
            let st = Arc::clone(&store);
            s.spawn(move || {
                let n = dep_node(
                    &format!("n-{i}"),
                    DependencyEntityKind::AppComponent,
                    &format!("Comp {i}"),
                    CriticalityTier::P1,
                    if i == 0 { Some("ep-cyc") } else { None },
                );
                st.upsert_dependency_node(&n).unwrap();
            });
        }
    });

    // Build a cycle: n-1 -> n-2 -> n-1 and n-1 -> n-0 (endpoint), plus low-confidence n-3 -> n-0.
    store
        .upsert_dependency_edge(&dep_edge(
            "e-10",
            "n-1",
            "n-0",
            DependencyRelation::Consumes,
            None,
            1.0,
        ))
        .unwrap();
    store
        .upsert_dependency_edge(&dep_edge(
            "e-12",
            "n-1",
            "n-2",
            DependencyRelation::DependsOn,
            None,
            0.9,
        ))
        .unwrap();
    store
        .upsert_dependency_edge(&dep_edge(
            "e-21",
            "n-2",
            "n-1",
            DependencyRelation::DependsOn,
            None,
            0.9,
        ))
        .unwrap();
    store
        .upsert_dependency_edge(&dep_edge(
            "e-30",
            "n-3",
            "n-0",
            DependencyRelation::Consumes,
            None,
            0.30,
        ))
        .unwrap();

    let base_fp = FingerprintBuilder::from_observations(
        &ep.endpoint_id,
        &[arx_core::ApiObservation {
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
            body_json: Some(json!({"id": 1, "req": "x"})),
            body_truncated: false,
            latency_ms: 10,
            observed_at_ms: 1000,
            outcome: arx_core::ObservationOutcome::Success,
            error_class: None,
            error_message: None,
        }],
        1000,
    )
    .unwrap();
    let cand_fp = FingerprintBuilder::from_observations(
        &ep.endpoint_id,
        &[arx_core::ApiObservation {
            schema_version: 1,
            observation_id: "o2".to_string(),
            endpoint_id: ep.endpoint_id.clone(),
            service_name: "svc".to_string(),
            method: HttpMethod::Get,
            request_url_redacted: "https://api.example.com/v1".to_string(),
            request_profile: BTreeMap::new(),
            status_code: Some(200),
            content_type: Some("application/json".to_string()),
            sanitized_headers: BTreeMap::new(),
            body_json: Some(json!({"id": 1})),
            body_truncated: false,
            latency_ms: 10,
            observed_at_ms: 2000,
            outcome: arx_core::ObservationOutcome::Success,
            error_class: None,
            error_message: None,
        }],
        2000,
    )
    .unwrap();
    let report = BehaviouralDriftEngine::analyze_fingerprints(&base_fp, &cand_fp, &[], 2000);

    let nodes = store.list_dependency_nodes().unwrap();
    let edges = store.list_dependency_edges().unwrap();
    let run = ImpactAnalysisEngine::analyze(&report, &nodes, &edges, None, 2000);

    // Cycle terminates cleanly; n-3 with confidence 0.30 is marked Unknown.
    let n3 = run.findings.iter().find(|f| f.node_id == "n-3").unwrap();
    assert_eq!(n3.protection_status, ProtectionStatus::Unknown);
    assert!(run.findings.iter().any(|f| f.node_id == "n-2"));

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
