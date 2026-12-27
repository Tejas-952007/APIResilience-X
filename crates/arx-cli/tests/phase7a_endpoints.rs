//! Phase 7A Browser-First Endpoint Management API & Security Tests.

use std::sync::Arc;

use reqwest::StatusCode;
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use arx_cli::{bootstrap_storage, build_router_with_config, AppState};
use arx_core::ArxConfig;

async fn spawn_api(allow_local_http: bool) -> (String, oneshot::Sender<()>, std::path::PathBuf) {
    let tmp_dir = std::env::temp_dir().join(format!(
        "arx_p7a_{}_{}",
        std::process::id(),
        allow_local_http
    ));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        allow_insecure_http_local: allow_local_http,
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
    tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await
            .unwrap();
    });
    (format!("http://{addr}"), tx, tmp_dir)
}

#[tokio::test]
async fn phase7a_endpoint_registration_validation_duplicates_and_ssrf() {
    // 1. Default strict mode (`allow_insecure_http_local = false`)
    let (base_strict, tx_strict, dir_strict) = spawn_api(false).await;
    let client = reqwest::Client::new();

    // Plaintext local HTTP must be forbidden when `--allow-local-http` is off
    let r_local = client
        .post(format!("{base_strict}/api/endpoints"))
        .json(&json!({
            "endpoint_id": "cust-local",
            "service_name": "customer",
            "method": "GET",
            "path_template": "/users/usr_1",
            "base_url": "http://127.0.0.1:9101"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(r_local.status(), StatusCode::FORBIDDEN);

    // Public HTTPS succeeds (201 Created), persists, and rejects duplicate ID (409 Conflict)
    let r_ok = client
        .post(format!("{base_strict}/api/endpoints"))
        .json(&json!({
            "endpoint_id": "orders-v1",
            "service_name": "orders",
            "method": "post",
            "path_template": "/v1/orders",
            "base_url": "https://api.example.com/"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(r_ok.status(), StatusCode::CREATED);
    let created: Value = r_ok.json().await.unwrap();
    assert_eq!(created["endpoint_id"], "orders-v1");
    assert_eq!(created["method"], "POST");
    assert_eq!(created["base_url"], "https://api.example.com");

    let r_dup = client
        .post(format!("{base_strict}/api/endpoints"))
        .json(&json!({
            "endpoint_id": "orders-v1",
            "service_name": "orders",
            "method": "GET",
            "path_template": "/v1/orders",
            "base_url": "https://api.example.com"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(r_dup.status(), StatusCode::CONFLICT);

    // Retrieval via GET /api/endpoints
    let list: Value = client
        .get(format!("{base_strict}/api/endpoints"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["endpoint_id"], "orders-v1");

    // Validation & SSRF rejections
    let bad_cases = [
        (
            json!({"endpoint_id": "", "service_name": "svc", "method": "GET", "path_template": "/a", "base_url": "https://api.example.com"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"endpoint_id": "bad id", "service_name": "svc", "method": "GET", "path_template": "/a", "base_url": "https://api.example.com"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"endpoint_id": "ep-1", "service_name": "svc", "method": "TRACE", "path_template": "/a", "base_url": "https://api.example.com"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"endpoint_id": "ep-1", "service_name": "svc", "method": "GET", "path_template": "no-leading-slash", "base_url": "https://api.example.com"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"endpoint_id": "ep-1", "service_name": "svc", "method": "GET", "path_template": "/a", "base_url": "not-a-url"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            json!({"endpoint_id": "ep-meta", "service_name": "evil", "method": "GET", "path_template": "/latest/meta-data/", "base_url": "http://169.254.169.254"}),
            StatusCode::FORBIDDEN,
        ),
        (
            json!({"endpoint_id": "ep-priv", "service_name": "evil", "method": "GET", "path_template": "/", "base_url": "https://10.0.0.1"}),
            StatusCode::FORBIDDEN,
        ),
        (
            json!({"endpoint_id": "ep-cred", "service_name": "evil", "method": "GET", "path_template": "/", "base_url": "https://user:pass@api.example.com"}),
            StatusCode::FORBIDDEN,
        ),
    ];
    for (payload, expected) in bad_cases {
        let r = client
            .post(format!("{base_strict}/api/endpoints"))
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), expected, "payload={payload}");
    }

    let _ = tx_strict.send(());
    let _ = std::fs::remove_dir_all(&dir_strict);

    // 2. Local-HTTP opt-in mode still blocks metadata/private IPs while permitting 127.0.0.1
    let (base_local, tx_local, dir_local) = spawn_api(true).await;
    let r_sim = client
        .post(format!("{base_local}/api/endpoints"))
        .json(&json!({
            "endpoint_id": "cust-user-1",
            "service_name": "customer",
            "method": "GET",
            "path_template": "/users/usr_1",
            "base_url": "http://127.0.0.1:9101"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(r_sim.status(), StatusCode::CREATED);

    let r_meta_still_blocked = client
        .post(format!("{base_local}/api/endpoints"))
        .json(&json!({
            "endpoint_id": "ssrf-meta",
            "service_name": "evil",
            "method": "GET",
            "path_template": "/latest/meta-data/",
            "base_url": "http://169.254.169.254"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(r_meta_still_blocked.status(), StatusCode::FORBIDDEN);

    let _ = tx_local.send(());
    let _ = std::fs::remove_dir_all(&dir_local);
}
