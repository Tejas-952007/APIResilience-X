//! Phase 6 Control Plane API (`/api/*`) End-to-End Integration Tests.

use std::collections::BTreeMap;
use std::sync::Arc;

use reqwest::StatusCode;
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::{oneshot, watch};

use arx_cli::simulator::{customer_router, serve_simulator, SimScenario, SimServiceState};
use arx_cli::{bootstrap_storage, build_router_with_config, AppState};
use arx_core::{
    ApiEndpoint, ArxConfig, CriticalityTier, DependencyEdge, DependencyEntityKind,
    DependencyEvidenceKind, DependencyNode, DependencyRelation, EndpointId, HttpMethod,
};

#[tokio::test]
async fn phase6_api_full_recovery_lifecycle_and_unsafe_rejection() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p6_api_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        allow_insecure_http_local: true,
        ..ArxConfig::default()
    };

    let (store, audit) = bootstrap_storage(&cfg).expect("bootstrap");

    let (sim_tx, sim_rx) = watch::channel(false);
    let mut rx_c = sim_rx.clone();
    let sim_addr = serve_simulator(
        "127.0.0.1:0".parse().unwrap(),
        customer_router(SimServiceState::new("customer", SimScenario::Baseline)),
        async move {
            let _ = rx_c.changed().await;
        },
    )
    .await
    .unwrap();
    let sim_url = format!("http://{sim_addr}");

    let ep = ApiEndpoint {
        endpoint_id: EndpointId("cust-user-1".to_string()),
        service_name: "customer".to_string(),
        method: HttpMethod::Get,
        path_template: "/users/usr_1".to_string(),
        base_url: sim_url.clone(),
        auth_profile: None,
        tags: BTreeMap::new(),
    };
    store.upsert_endpoint(&ep, 1000).unwrap();

    for (id, kind, ep_link) in [
        (
            "cust-user-1",
            DependencyEntityKind::ExternalEndpoint,
            Some("cust-user-1"),
        ),
        ("crm-sync", DependencyEntityKind::AppComponent, None),
        ("checkout-wf", DependencyEntityKind::Workflow, None),
    ] {
        store
            .upsert_dependency_node(&DependencyNode {
                node_id: id.to_string(),
                kind,
                name: id.to_string(),
                criticality: CriticalityTier::P0,
                endpoint_id: ep_link.map(|s| EndpointId(s.to_string())),
                metadata: BTreeMap::new(),
                created_at_ms: 1000,
            })
            .unwrap();
    }
    store
        .upsert_dependency_edge(&DependencyEdge {
            edge_id: "e1".to_string(),
            from_node_id: "crm-sync".to_string(),
            to_node_id: "cust-user-1".to_string(),
            relation: DependencyRelation::ReadsField,
            field_pointer: Some("/name".to_string()),
            access_mode: None,
            evidence_kind: DependencyEvidenceKind::ExplicitRegistration,
            evidence_ref: None,
            confidence: 1.0,
            first_observed_ms: 1000,
            last_observed_ms: 1000,
            note: None,
        })
        .unwrap();
    store
        .upsert_dependency_edge(&DependencyEdge {
            edge_id: "e2".to_string(),
            from_node_id: "checkout-wf".to_string(),
            to_node_id: "crm-sync".to_string(),
            relation: DependencyRelation::DependsOn,
            field_pointer: None,
            access_mode: None,
            evidence_kind: DependencyEvidenceKind::ManualDeclaration,
            evidence_ref: None,
            confidence: 0.95,
            first_observed_ms: 1000,
            last_observed_ms: 1000,
            note: None,
        })
        .unwrap();

    let state = AppState {
        store: Arc::clone(&store),
        audit: Arc::clone(&audit),
    };
    let app = build_router_with_config(state, cfg);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let api_addr = listener.local_addr().unwrap();
    let (srv_tx, srv_rx) = oneshot::channel::<()>();
    let srv_handle = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = srv_rx.await;
            })
            .await
            .unwrap();
    });
    let base = format!("http://{api_addr}");
    let client = reqwest::Client::new();

    // 1. Overview & endpoints
    let ov: Value = client
        .get(format!("{base}/api/overview"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(ov["endpoints_count"], 1);
    assert_eq!(ov["audit_chain_verified"], true);

    // 2. Baseline observe x2 & fingerprint
    for _ in 0..2 {
        let r = client
            .post(format!("{base}/api/observe"))
            .json(&json!({"endpoint_id": "cust-user-1"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
    let fp_res = client
        .post(format!("{base}/api/fingerprint"))
        .json(&json!({"endpoint_id": "cust-user-1", "limit": 2}))
        .send()
        .await
        .unwrap();
    assert_eq!(fp_res.status(), StatusCode::OK);

    // 3. Introduce rename drift
    assert_eq!(
        client
            .post(format!("{sim_url}/_sim/scenario"))
            .json(&json!({"scenario": SimScenario::RenameNameToDisplayName}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let obs_drift: Value = client
        .post(format!("{base}/api/observe"))
        .json(&json!({"endpoint_id": "cust-user-1"}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let drifted_body = obs_drift["body_json"].clone();

    let diff: Value = client
        .get(format!("{base}/api/diff?endpoint_id=cust-user-1&limit=1"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_ne!(diff["verdict"]["classification"], "NON_BREAKING");

    // 4. Impact before adapter
    let imp_before: Value = client
        .post(format!("{base}/api/impact/analyze"))
        .json(&json!({"endpoint_id": "cust-user-1", "limit": 1}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(imp_before["blast_radius_count"], 2);
    let run_before_id = imp_before["run_id"].as_str().unwrap().to_string();

    // 5. Propose -> Validate -> Regress -> Approve -> Activate -> Apply
    let prop: Value = client
        .post(format!("{base}/api/adapters/propose"))
        .json(&json!({"endpoint_id": "cust-user-1", "limit": 1}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let adp_id = prop["spec"]["adapter_id"].as_str().unwrap();

    assert_eq!(
        client
            .post(format!("{base}/api/adapters/{adp_id}/validate"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let reg: Value = client
        .post(format!("{base}/api/adapters/{adp_id}/regress"))
        .json(&json!({"schema": {"type":"object","required":["id","name","email"]}}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(reg["passed"], true);

    // Invalid approval actors must be rejected with 4xx (`AUD-6.5-01`)
    for bad_payload in [
        json!({"actor": ""}),
        json!({"actor": "   "}),
        json!({"actor": "tejas\nadmin"}),
        json!({"actor": "a".repeat(65)}),
        json!({}),
    ] {
        let r = client
            .post(format!("{base}/api/adapters/{adp_id}/approve"))
            .json(&bad_payload)
            .send()
            .await
            .unwrap();
        assert!(
            r.status().is_client_error(),
            "expected 4xx for {bad_payload}, got {}",
            r.status()
        );
    }

    // Leading/trailing whitespace is trimmed cleanly
    let approved_resp = client
        .post(format!("{base}/api/adapters/{adp_id}/approve"))
        .json(&json!({"actor": "  tejas  "}))
        .send()
        .await
        .unwrap();
    assert_eq!(approved_resp.status(), StatusCode::OK);
    let approved_json: Value = approved_resp.json().await.unwrap();
    assert_eq!(approved_json["approval_actor"], "tejas");
    assert_eq!(
        client
            .post(format!("{base}/api/adapters/{adp_id}/activate"))
            .json(&json!({"actor": "tejas"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    let applied: Value = client
        .post(format!("{base}/api/adapters/apply"))
        .json(&json!({"endpoint_id": "cust-user-1", "payload": drifted_body}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(applied["recovered"]["name"], "Ada Lovelace");

    // 6. Impact after activation & snapshot reproduction
    let imp_after: Value = client
        .post(format!("{base}/api/impact/analyze"))
        .json(&json!({"endpoint_id": "cust-user-1", "limit": 1}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(imp_after["blast_radius_count"], 0);

    let repro: Value = client
        .post(format!("{base}/api/impact/reproduce"))
        .json(&json!({"run_id": run_before_id}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(repro["is_historical_reproduction"], true);
    assert_eq!(repro["blast_radius_count"], 2);

    // 7. Unsafe drift rejection: required_field_removed cannot auto-synthesize Tier-0 recovery
    assert_eq!(
        client
            .post(format!("{sim_url}/_sim/scenario"))
            .json(&json!({"scenario": SimScenario::RequiredFieldRemoved}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        client
            .post(format!("{base}/api/observe"))
            .json(&json!({"endpoint_id": "cust-user-1"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let unsafe_prop = client
        .post(format!("{base}/api/adapters/propose"))
        .json(&json!({"endpoint_id": "cust-user-1", "limit": 1}))
        .send()
        .await
        .unwrap();
    assert_eq!(unsafe_prop.status(), StatusCode::BAD_REQUEST);

    // 8. Audit trail verified
    let aud: Value = client
        .get(format!("{base}/api/audit?limit=20"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(aud["chain_verified"], true);

    let _ = srv_tx.send(());
    let _ = sim_tx.send(true);
    let _ = srv_handle.await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
