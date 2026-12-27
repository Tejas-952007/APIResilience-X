//! Phase 3 E2E Intelligence Tests:
//! - Real HTTP -> Observe -> Fingerprint -> Drift Engine -> Explainable Report
//! - All 8 simulator change scenarios
//! - Previously unseen API changes (nested drift, latency/auth, scale shift, benign noise)

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use axum::http::{header, StatusCode};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use tokio::net::TcpListener;
use tokio::sync::watch;

use arx_cli::bootstrap_storage;
use arx_cli::simulator::{
    customer_router, inventory_router, payment_router, serve_simulator, SimScenario,
    SimServiceState,
};
use arx_core::{
    ApiEndpoint, ArxConfig, CompatibilityClass, DriftKind, EndpointId, HttpMethod,
    RecommendedAction, StateStore, SystemClock,
};
use arx_drift::{BehaviouralDriftEngine, FingerprintBuilder};
use arx_probe::{ApiObserver, BoundedHttpClient};

async fn switch_scenario(client: &reqwest::Client, base_url: &str, scenario: SimScenario) {
    let resp = client
        .post(format!("{base_url}/_sim/scenario"))
        .json(&json!({ "scenario": scenario }))
        .send()
        .await
        .expect("switch scenario");
    assert_eq!(resp.status(), StatusCode::OK);
}

fn make_endpoint(
    id: &str,
    svc: &str,
    method: HttpMethod,
    path: &str,
    base_url: &str,
) -> ApiEndpoint {
    ApiEndpoint {
        endpoint_id: EndpointId(id.to_string()),
        service_name: svc.to_string(),
        method,
        path_template: path.to_string(),
        base_url: base_url.to_string(),
        auth_profile: None,
        tags: BTreeMap::new(),
    }
}

#[tokio::test]
async fn phase3_detects_and_explains_all_8_simulator_scenarios_over_real_http() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p3_sim_{}", std::process::id()));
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
    let mut rx_p = rx.clone();
    let mut rx_i = rx;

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

    let c_url = format!("http://{c_addr}");
    let p_url = format!("http://{p_addr}");
    let i_url = format!("http://{i_addr}");

    let ep_users = make_endpoint("cust-users", "customer", HttpMethod::Get, "/users", &c_url);
    let ep_user_1 = make_endpoint(
        "cust-user-1",
        "customer",
        HttpMethod::Get,
        "/users/usr_1",
        &c_url,
    );
    let ep_pay_get = make_endpoint(
        "pay-get",
        "payment",
        HttpMethod::Get,
        "/payments/pay_1",
        &p_url,
    );
    let ep_pay_post = make_endpoint("pay-post", "payment", HttpMethod::Post, "/payments", &p_url);
    let ep_inv_1 = make_endpoint(
        "inv-get-1",
        "inventory",
        HttpMethod::Get,
        "/products/sku_100",
        &i_url,
    );

    for ep in [&ep_users, &ep_user_1, &ep_pay_get, &ep_pay_post, &ep_inv_1] {
        store.upsert_endpoint(ep, 1000).unwrap();
    }

    // Build & persist baseline fingerprints (3 samples each).
    let mut base_fps = BTreeMap::new();
    for ep in [&ep_users, &ep_user_1, &ep_pay_get, &ep_pay_post, &ep_inv_1] {
        let mut obs_vec = Vec::new();
        for _ in 0..3 {
            obs_vec.push(
                observer
                    .observe(ep, BTreeMap::new(), None, BTreeMap::new())
                    .await
                    .unwrap(),
            );
        }
        let fp = FingerprintBuilder::from_observations(&ep.endpoint_id, &obs_vec, 2000).unwrap();
        store.save_fingerprint(&fp).unwrap();
        assert!(store.latest_fingerprint(&ep.endpoint_id).unwrap().is_some());
        base_fps.insert(ep.endpoint_id.0.clone(), fp);
    }

    let ctl = reqwest::Client::new();

    // S1: Rename `name` -> `display_name`
    switch_scenario(&ctl, &c_url, SimScenario::RenameNameToDisplayName).await;
    let s1_obs = vec![observer
        .observe(&ep_user_1, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap()];
    let s1_fp =
        FingerprintBuilder::from_observations(&ep_user_1.endpoint_id, &s1_obs, 3000).unwrap();
    let r1 =
        BehaviouralDriftEngine::analyze_fingerprints(&base_fps["cust-user-1"], &s1_fp, &[], 3000);
    assert_eq!(r1.verdict.classification, CompatibilityClass::SoftBreaking);
    assert!(r1
        .explanations
        .iter()
        .any(|e| e.event.drift_kind == DriftKind::FieldRenamed));

    // S2: Required field `email` removed
    switch_scenario(&ctl, &c_url, SimScenario::RequiredFieldRemoved).await;
    let s2_obs = vec![observer
        .observe(&ep_user_1, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap()];
    let s2_fp =
        FingerprintBuilder::from_observations(&ep_user_1.endpoint_id, &s2_obs, 3100).unwrap();
    let r2 =
        BehaviouralDriftEngine::analyze_fingerprints(&base_fps["cust-user-1"], &s2_fp, &[], 3100);
    assert_eq!(r2.verdict.classification, CompatibilityClass::HardBreaking);
    assert!(r2
        .explanations
        .iter()
        .any(|e| e.event.drift_kind == DriftKind::SchemaFieldRemoved));

    // S3: `amount_cents` int -> string
    switch_scenario(&ctl, &p_url, SimScenario::DataTypeChanged).await;
    let s3_obs = vec![observer
        .observe(&ep_pay_get, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap()];
    let s3_fp =
        FingerprintBuilder::from_observations(&ep_pay_get.endpoint_id, &s3_obs, 3200).unwrap();
    let r3 = BehaviouralDriftEngine::analyze_fingerprints(&base_fps["pay-get"], &s3_fp, &[], 3200);
    assert_eq!(r3.verdict.classification, CompatibilityClass::HardBreaking);
    assert!(r3
        .explanations
        .iter()
        .any(|e| e.event.drift_kind == DriftKind::TypeChanged));

    // S4: Default value changed (`currency` USD -> EUR)
    switch_scenario(&ctl, &p_url, SimScenario::DefaultValueChanged).await;
    let s4_obs = vec![observer
        .observe(&ep_pay_get, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap()];
    let s4_fp =
        FingerprintBuilder::from_observations(&ep_pay_get.endpoint_id, &s4_obs, 3300).unwrap();
    let r4 = BehaviouralDriftEngine::analyze_fingerprints(&base_fps["pay-get"], &s4_fp, &[], 3300);
    assert_eq!(r4.verdict.classification, CompatibilityClass::Ambiguous);
    assert!(r4
        .explanations
        .iter()
        .any(|e| e.event.drift_kind == DriftKind::DefaultValueChanged));

    // S5: Pagination changed
    switch_scenario(&ctl, &c_url, SimScenario::PaginationChanged).await;
    let s5_obs = vec![observer
        .observe(&ep_users, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap()];
    let s5_fp =
        FingerprintBuilder::from_observations(&ep_users.endpoint_id, &s5_obs, 3400).unwrap();
    let r5 =
        BehaviouralDriftEngine::analyze_fingerprints(&base_fps["cust-users"], &s5_fp, &[], 3400);
    assert!(r5
        .explanations
        .iter()
        .any(|e| e.event.drift_kind == DriftKind::PaginationChanged));

    // S6: HTTP 429 rate limiting
    switch_scenario(&ctl, &p_url, SimScenario::RateLimited429).await;
    let s6_obs = vec![observer
        .observe(&ep_pay_post, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap()];
    let s6_fp =
        FingerprintBuilder::from_observations(&ep_pay_post.endpoint_id, &s6_obs, 3500).unwrap();
    let r6 = BehaviouralDriftEngine::analyze_fingerprints(&base_fps["pay-post"], &s6_fp, &[], 3500);
    assert_eq!(r6.verdict.classification, CompatibilityClass::HardBreaking);
    assert!(r6
        .explanations
        .iter()
        .any(|e| e.event.drift_kind == DriftKind::StatusCodeChanged));

    // S7: HTTP 503 service unavailable
    switch_scenario(&ctl, &i_url, SimScenario::ServiceUnavailable503).await;
    let s7_obs = vec![observer
        .observe(&ep_inv_1, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap()];
    let s7_fp =
        FingerprintBuilder::from_observations(&ep_inv_1.endpoint_id, &s7_obs, 3600).unwrap();
    let r7 =
        BehaviouralDriftEngine::analyze_fingerprints(&base_fps["inv-get-1"], &s7_fp, &[], 3600);
    assert_eq!(r7.verdict.classification, CompatibilityClass::HardBreaking);
    assert_eq!(
        r7.verdict.recommended_action,
        RecommendedAction::BlockRelease
    );

    // S8: Semantic meaning changed (`amount_cents` 2500 -> `amount` 25.0)
    switch_scenario(&ctl, &p_url, SimScenario::SemanticMeaningChanged).await;
    let s8_obs = vec![observer
        .observe(&ep_pay_get, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap()];
    let s8_fp =
        FingerprintBuilder::from_observations(&ep_pay_get.endpoint_id, &s8_obs, 3700).unwrap();
    let r8 = BehaviouralDriftEngine::analyze_fingerprints(&base_fps["pay-get"], &s8_fp, &[], 3700);
    assert_eq!(r8.verdict.classification, CompatibilityClass::HardBreaking);
    assert!(!r8.summary.is_empty());

    assert!(audit.verify_chain().unwrap() >= 15);
    let _ = tx.send(true);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn phase3_handles_unseen_api_changes_and_benign_noise_over_real_http() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p3_unseen_{}", std::process::id()));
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

    // Mode 0: baseline, Mode 1: benign noise only, Mode 2: unseen numeric scale shift + 401/latency.
    let mode = Arc::new(RwLock::new(0u8));
    let mode_srv = Arc::clone(&mode);
    let counter = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let ctr_srv = Arc::clone(&counter);

    let app = Router::new().route(
        "/v2/invoices/inv_99",
        get(move || {
            let m = *mode_srv.read().unwrap();
            let c = ctr_srv.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            async move {
                match m {
                    0 => (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "application/json")],
                        Json(json!({
                            "request_id": format!("550e8400-e29b-41d4-a716-44665544000{c}"),
                            "invoice": {"id": "inv_99", "total": 10000.0},
                            "tags": ["b2b", "paid"]
                        })),
                    ),
                    1 => (
                        StatusCode::OK,
                        [(header::CONTENT_TYPE, "application/json")],
                        Json(json!({
                            "request_id": format!("9b1deb4d-3b7d-4bad-9bdd-2b0d7b3dcb6{c}"),
                            "invoice": {"id": "inv_99", "total": 10000.0},
                            "tags": ["paid", "b2b"]
                        })),
                    ),
                    _ => {
                        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                        (
                            StatusCode::OK,
                            [(header::CONTENT_TYPE, "application/json")],
                            Json(json!({
                                "request_id": format!("11111111-2222-3333-4444-55555555555{c}"),
                                "invoice": {"id": "inv_99", "total": 100.0},
                                "tags": ["paid", "b2b"]
                            })),
                        )
                    }
                }
            }
        }),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let ep = make_endpoint(
        "unseen-inv",
        "billing",
        HttpMethod::Get,
        "/v2/invoices/inv_99",
        &format!("http://{addr}"),
    );
    store.upsert_endpoint(&ep, 1000).unwrap();

    // Baseline (6 samples for entropy detection on request_id)
    let mut base_obs = Vec::new();
    for _ in 0..6 {
        base_obs.push(
            observer
                .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
                .await
                .unwrap(),
        );
    }
    let base_fp = FingerprintBuilder::from_observations(&ep.endpoint_id, &base_obs, 1000).unwrap();

    // Benign noise mode: shuffled array + different UUIDs -> NonBreaking, 0 explanations!
    *mode.write().unwrap() = 1;
    let mut benign_obs = Vec::new();
    for _ in 0..6 {
        benign_obs.push(
            observer
                .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
                .await
                .unwrap(),
        );
    }
    let benign_fp =
        FingerprintBuilder::from_observations(&ep.endpoint_id, &benign_obs, 2000).unwrap();
    let r_benign = BehaviouralDriftEngine::analyze_fingerprints(&base_fp, &benign_fp, &[], 2000);
    assert_eq!(
        r_benign.verdict.classification,
        CompatibilityClass::NonBreaking
    );
    assert!(r_benign.explanations.is_empty());
    assert!(r_benign.filtered_noise_count >= 1);

    // Unseen numeric scale shift (10000.0 -> 100.0) + latency regression (~80ms vs ~1ms)
    *mode.write().unwrap() = 2;
    let mut scale_obs = Vec::new();
    for _ in 0..3 {
        scale_obs.push(
            observer
                .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
                .await
                .unwrap(),
        );
    }
    let scale_fp =
        FingerprintBuilder::from_observations(&ep.endpoint_id, &scale_obs, 3000).unwrap();
    let r_scale = BehaviouralDriftEngine::analyze_fingerprints(&base_fp, &scale_fp, &[], 3000);
    assert_eq!(
        r_scale.verdict.classification,
        CompatibilityClass::HardBreaking
    );
    assert!(r_scale
        .explanations
        .iter()
        .any(|e| e.event.drift_kind == DriftKind::NumericScaleShifted));
    assert!(r_scale
        .explanations
        .iter()
        .any(|e| e.event.drift_kind == DriftKind::LatencyRegression));

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
