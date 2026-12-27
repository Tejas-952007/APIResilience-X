//! Phase 7C Browser-First Simulator Management API & Security Tests.

use std::sync::Arc;

use reqwest::StatusCode;
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::{oneshot, watch};

use arx_cli::api::SimTargets;
use arx_cli::simulator::{
    customer_router, inventory_router, payment_router, serve_simulator, SimScenario,
    SimServiceState,
};
use arx_cli::{bootstrap_storage, build_router_with_sim, AppState};
use arx_core::ArxConfig;

async fn spawn_api_with_sim(
    tmp_dir: &std::path::Path,
    targets: SimTargets,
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
    let app = build_router_with_sim(state, cfg, targets);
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
async fn phase7c_simulator_control_all_8_scenarios_reset_audit_and_concurrency() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p7c_sim_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let (sim_tx, sim_rx) = watch::channel(false);
    let mut rx_c = sim_rx.clone();
    let mut rx_p = sim_rx.clone();
    let mut rx_i = sim_rx;
    let c_addr = serve_simulator(
        "127.0.0.1:0".parse().unwrap(),
        customer_router(SimServiceState::new("customer", SimScenario::Baseline)),
        async move {
            let _ = rx_c.changed().await;
        },
    )
    .await
    .unwrap();
    let p_addr = serve_simulator(
        "127.0.0.1:0".parse().unwrap(),
        payment_router(SimServiceState::new("payment", SimScenario::Baseline)),
        async move {
            let _ = rx_p.changed().await;
        },
    )
    .await
    .unwrap();
    let i_addr = serve_simulator(
        "127.0.0.1:0".parse().unwrap(),
        inventory_router(SimServiceState::new("inventory", SimScenario::Baseline)),
        async move {
            let _ = rx_i.changed().await;
        },
    )
    .await
    .unwrap();

    let targets = SimTargets {
        customer_url: format!("http://{c_addr}"),
        payment_url: format!("http://{p_addr}"),
        inventory_url: format!("http://{i_addr}"),
    };
    let (base, tx, handle) = spawn_api_with_sim(&tmp_dir, targets.clone()).await;
    let client = reqwest::Client::new();

    // 1. Service & scenario listing
    let services: Value = client
        .get(format!("{base}/api/sim/services"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(services.as_array().unwrap().len(), 3);
    for svc in services.as_array().unwrap() {
        assert_eq!(svc["reachable"], true);
        assert_eq!(svc["active_scenario"], "baseline");
    }

    // 2. Activate and verify all 8 essential scenarios
    let cases = [
        ("customer", "rename_name_to_display_name"),
        ("customer", "required_field_removed"),
        ("customer", "pagination_changed"),
        ("payment", "data_type_changed"),
        ("payment", "default_value_changed"),
        ("payment", "rate_limited429"),
        ("payment", "semantic_meaning_changed"),
        ("inventory", "service_unavailable503"),
    ];
    for (svc_id, scen) in cases {
        let r = client
            .post(format!("{base}/api/sim/scenario"))
            .json(&json!({"service_id": svc_id, "scenario": scen}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK, "{svc_id}:{scen}");
        let body: Value = r.json().await.unwrap();
        assert_eq!(body["scenario"], scen);
    }

    // Verify actual simulator HTTP endpoints reflect active scenarios (429 & 503)
    let pay_429 = client
        .post(format!("{base}/api/sim/scenario"))
        .json(&json!({"service_id": "payment", "scenario": "rate_limited429"}))
        .send()
        .await
        .unwrap();
    assert_eq!(pay_429.status(), StatusCode::OK);
    let raw_pay = client
        .post(format!("{}/payments", targets.payment_url))
        .json(&json!({"amount_cents": 2500, "currency": "USD"}))
        .send()
        .await
        .unwrap();
    assert_eq!(raw_pay.status(), StatusCode::TOO_MANY_REQUESTS);

    let raw_inv = client
        .get(format!("{}/products/prod_1", targets.inventory_url))
        .send()
        .await
        .unwrap();
    assert_eq!(raw_inv.status(), StatusCode::SERVICE_UNAVAILABLE);

    // 3. Reset all back to baseline
    let r_reset = client
        .post(format!("{base}/api/sim/reset"))
        .json(&json!({"service_id": "all"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r_reset.status(), StatusCode::OK);

    let services_after: Value = client
        .get(format!("{base}/api/sim/services"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    for svc in services_after.as_array().unwrap() {
        assert_eq!(svc["active_scenario"], "baseline");
    }

    // 4. Reject unknown service, unknown scenario, cross-service unsupported scenario, malformed JSON
    for bad in [
        json!({"service_id": "unknown", "scenario": "baseline"}),
        json!({"service_id": "customer", "scenario": "nonexistent_scenario"}),
        json!({"service_id": "customer", "scenario": "service_unavailable503"}),
    ] {
        let r = client
            .post(format!("{base}/api/sim/scenario"))
            .json(&bad)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::BAD_REQUEST, "bad={bad}");
    }
    let r_malformed = client
        .post(format!("{base}/api/sim/scenario"))
        .header("content-type", "application/json")
        .body("{bad")
        .send()
        .await
        .unwrap();
    assert_eq!(r_malformed.status(), StatusCode::BAD_REQUEST);

    // 5. Concurrent scenario updates preserve audit chain
    let mut futs = Vec::new();
    for idx in 0..6 {
        let cl = client.clone();
        let url = format!("{base}/api/sim/scenario");
        let sc = if idx % 2 == 0 {
            "rename_name_to_display_name"
        } else {
            "baseline"
        };
        futs.push(tokio::spawn(async move {
            cl.post(url)
                .json(&json!({"service_id": "customer", "scenario": sc}))
                .send()
                .await
                .unwrap()
                .status()
        }));
    }
    for f in futs {
        assert_eq!(f.await.unwrap(), StatusCode::OK);
    }

    let aud: Value = client
        .get(format!("{base}/api/audit?limit=40"))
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
    assert!(actions.contains(&"SIMULATOR_SCENARIO_CHANGED"));
    assert!(actions.contains(&"SIMULATOR_SCENARIO_RESET"));

    let _ = sim_tx.send(true);
    let _ = tx.send(());
    let _ = handle.await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn phase7c_simulator_unavailable_and_loopback_policy_are_enforced() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p7c_down_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);

    // Point customer at closed localhost port and payment at non-loopback metadata IP
    let targets = SimTargets {
        customer_url: "http://127.0.0.1:1".to_string(),
        payment_url: "http://169.254.169.254".to_string(),
        inventory_url: "http://127.0.0.1:2".to_string(),
    };
    let (base, tx, handle) = spawn_api_with_sim(&tmp_dir, targets).await;
    let client = reqwest::Client::new();

    let services: Value = client
        .get(format!("{base}/api/sim/services"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(services[0]["reachable"], false);
    assert_eq!(services[1]["reachable"], false);

    let r_unavail = client
        .post(format!("{base}/api/sim/scenario"))
        .json(&json!({"service_id": "customer", "scenario": "rename_name_to_display_name"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r_unavail.status(), StatusCode::SERVICE_UNAVAILABLE);

    let r_ssrf = client
        .post(format!("{base}/api/sim/scenario"))
        .json(&json!({"service_id": "payment", "scenario": "data_type_changed"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r_ssrf.status(), StatusCode::FORBIDDEN);

    let _ = tx.send(());
    let _ = handle.await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
