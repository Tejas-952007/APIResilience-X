//! Phase 7B Browser-First Dependency Graph Management API & Persistence Tests.

use std::sync::Arc;

use reqwest::StatusCode;
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use arx_cli::{bootstrap_storage, build_router_with_config, AppState};
use arx_core::ArxConfig;

async fn spawn_on_dir(
    tmp_dir: &std::path::Path,
) -> (String, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        allow_insecure_http_local: true,
        ..ArxConfig::default()
    };
    let (store, audit) = bootstrap_storage(&cfg).expect("bootstrap");
    let state = AppState {
        store: Arc::clone(&store),
        audit: Arc::clone(&audit),
    };
    let app = build_router_with_config(state, cfg);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = oneshot::channel::<()>();
    let handle = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await
            .unwrap();
    });
    (format!("http://{addr}"), tx, handle)
}

#[tokio::test]
async fn phase7b_dependency_nodes_edges_validation_persistence_and_audit() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p7b_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let (base, tx, handle) = spawn_on_dir(&tmp_dir).await;
    let client = reqwest::Client::new();

    // Register endpoint first via Phase 7A API
    assert_eq!(
        client
            .post(format!("{base}/api/endpoints"))
            .json(&json!({
                "endpoint_id": "cust-1",
                "service_name": "customer",
                "method": "GET",
                "path_template": "/users/usr_1",
                "base_url": "http://127.0.0.1:9101"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );

    // 1. Valid node creation
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/nodes"))
            .json(&json!({
                "node_id": "cust-1",
                "kind": "EXTERNAL_ENDPOINT",
                "name": "Customer Endpoint",
                "criticality": "P0",
                "endpoint_id": "cust-1"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/nodes"))
            .json(&json!({
                "node_id": "crm-sync",
                "kind": "APP_COMPONENT",
                "name": "CRM Sync Worker",
                "criticality": "P1"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );

    // 2. Duplicate node -> 409 Conflict; invalid kind / missing endpoint -> 400 / 404
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/nodes"))
            .json(&json!({"node_id": "crm-sync", "kind": "APP_COMPONENT", "name": "Dup"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/nodes"))
            .json(&json!({"node_id": "n-bad", "kind": "INVALID_KIND", "name": "Bad"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/nodes"))
            .json(&json!({"node_id": "n-missing-ep", "kind": "EXTERNAL_ENDPOINT", "name": "Missing", "endpoint_id": "no-such-ep"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );

    // 3. Valid edge creation
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/edges"))
            .json(&json!({
                "edge_id": "e-crm",
                "from_node_id": "crm-sync",
                "to_node_id": "cust-1",
                "relation": "READS_FIELD",
                "field_pointer": "/name",
                "evidence_kind": "EXPLICIT_REGISTRATION",
                "confidence": 1.0
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );

    // 4. Duplicate edge_id (409), duplicate logical edge (400), self-loop (400), nonexistent node (404), bad pointer/relation/evidence (400)
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/edges"))
            .json(&json!({
                "edge_id": "e-crm",
                "from_node_id": "crm-sync",
                "to_node_id": "cust-1",
                "relation": "READS_FIELD",
                "field_pointer": "/name"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/edges"))
            .json(&json!({
                "edge_id": "e-crm-dup-logical",
                "from_node_id": "crm-sync",
                "to_node_id": "cust-1",
                "relation": "READS_FIELD",
                "field_pointer": "/name"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/edges"))
            .json(&json!({
                "edge_id": "e-self",
                "from_node_id": "crm-sync",
                "to_node_id": "crm-sync",
                "relation": "DEPENDS_ON"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/edges"))
            .json(&json!({
                "edge_id": "e-missing",
                "from_node_id": "missing-node",
                "to_node_id": "cust-1",
                "relation": "CONSUMES"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/edges"))
            .json(&json!({
                "edge_id": "e-bad-ptr",
                "from_node_id": "crm-sync",
                "to_node_id": "cust-1",
                "relation": "READS_FIELD",
                "field_pointer": "bad_no_slash"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        client
            .post(format!("{base}/api/dependencies/edges"))
            .json(&json!({
                "edge_id": "e-bad-obs",
                "from_node_id": "crm-sync",
                "to_node_id": "cust-1",
                "relation": "CONSUMES",
                "evidence_kind": "OBSERVED_RUNTIME_ACCESS",
                "evidence_ref": "obs-does-not-exist"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );

    // 5. Audit chain records both mutations
    let aud: Value = client
        .get(format!("{base}/api/audit?limit=20"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(aud["chain_verified"], true);
    let actions: Vec<&str> = aud["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["action"].as_str())
        .collect();
    assert!(actions.contains(&"DEPENDENCY_NODE_REGISTERED"));
    assert!(actions.contains(&"DEPENDENCY_EDGE_REGISTERED"));

    // 6. Restart server on same DB and confirm persistence
    let _ = tx.send(());
    let _ = handle.await;

    let (base2, tx2, handle2) = spawn_on_dir(&tmp_dir).await;
    let graph: Value = client
        .get(format!("{base2}/api/dependencies"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(graph["nodes"].as_array().unwrap().len(), 2);
    assert_eq!(graph["edges"].as_array().unwrap().len(), 1);
    assert_eq!(graph["edges"][0]["edge_id"], "e-crm");

    let _ = tx2.send(());
    let _ = handle2.await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn phase7b_reproduces_browser_node_payload_and_json_error_responses() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p7b_repro_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let (base, tx, handle) = spawn_on_dir(&tmp_dir).await;
    let client = reqwest::Client::new();

    // 1. Unknown route must return structured JSON 404 (never empty body)
    let r_404 = client
        .post(format!("{base}/api/unknown-route"))
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(r_404.status(), StatusCode::NOT_FOUND);
    let body_404: Value = r_404.json().await.unwrap();
    assert!(body_404["error"].as_str().is_some());

    // 2. Exact browser payload before endpoint exists -> 404 JSON error, 0 nodes persisted
    let exact_payload = json!({
        "node_id": "customer-api-node",
        "kind": "SERVICE_MODULE",
        "name": "Customer API",
        "criticality": "P3",
        "endpoint_id": "cust-user-1"
    });
    let r_missing_ep = client
        .post(format!("{base}/api/dependencies/nodes"))
        .json(&exact_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(r_missing_ep.status(), StatusCode::NOT_FOUND);
    let err_json: Value = r_missing_ep.json().await.unwrap();
    assert!(err_json["error"].as_str().unwrap().contains("cust-user-1"));

    let g_empty: Value = client
        .get(format!("{base}/api/dependencies"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(g_empty["nodes"].as_array().unwrap().len(), 0);

    // 3. Register `cust-user-1`, then submit exact browser payload -> 201 Created + JSON body
    assert_eq!(
        client
            .post(format!("{base}/api/endpoints"))
            .json(&json!({
                "endpoint_id": "cust-user-1",
                "service_name": "customer",
                "method": "GET",
                "path_template": "/users/usr_1",
                "base_url": "http://127.0.0.1:9101"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );
    let r_ok = client
        .post(format!("{base}/api/dependencies/nodes"))
        .json(&exact_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(r_ok.status(), StatusCode::CREATED);
    assert_eq!(
        r_ok.headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/json")
    );
    let created: Value = r_ok.json().await.unwrap();
    assert_eq!(created["node_id"], "customer-api-node");
    assert_eq!(created["kind"], "SERVICE_MODULE");
    assert_eq!(created["criticality"], "P3");
    assert_eq!(created["endpoint_id"], "cust-user-1");

    // 4. Duplicate submission -> 409 Conflict JSON error, count stays 1
    let r_dup = client
        .post(format!("{base}/api/dependencies/nodes"))
        .json(&exact_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(r_dup.status(), StatusCode::CONFLICT);
    let dup_err: Value = r_dup.json().await.unwrap();
    assert!(dup_err["error"].as_str().is_some());

    let _ = tx.send(());
    let _ = handle.await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
