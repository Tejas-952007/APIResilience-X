//! End-to-end Phase 2 integration tests:
//! - Three real local HTTP simulator services (Customer, Payment, Inventory)
//! - Real HTTP observation via `ApiObserver` + `BoundedHttpClient`
//! - All 8 controlled change scenarios
//! - Security enforcement (SSRF, header allowlist, secret redaction, JSON depth, audit chain)

use std::collections::BTreeMap;
use std::sync::Arc;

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
    ApiEndpoint, ArxConfig, EndpointId, HttpMethod, ObservationOutcome, StateStore, SystemClock,
};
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
    service: &str,
    method: HttpMethod,
    path: &str,
    base_url: &str,
) -> ApiEndpoint {
    ApiEndpoint {
        endpoint_id: EndpointId(id.to_string()),
        service_name: service.to_string(),
        method,
        path_template: path.to_string(),
        base_url: base_url.to_string(),
        auth_profile: None,
        tags: BTreeMap::new(),
    }
}

#[tokio::test]
async fn real_observer_captures_baseline_and_all_8_change_scenarios() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p2_e2e_{}", std::process::id()));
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

    // Start all 3 simulated services on ephemeral loopback ports.
    let (tx, rx) = watch::channel(false);
    let mut rx_c = rx.clone();
    let mut rx_p = rx.clone();
    let mut rx_i = rx;

    let c_addr = serve_simulator(
        "127.0.0.1:0".parse().expect("addr"),
        customer_router(SimServiceState::new("customer", SimScenario::Baseline)),
        async move {
            let _ = rx_c.changed().await;
        },
    )
    .await
    .expect("start customer");
    let p_addr = serve_simulator(
        "127.0.0.1:0".parse().expect("addr"),
        payment_router(SimServiceState::new("payment", SimScenario::Baseline)),
        async move {
            let _ = rx_p.changed().await;
        },
    )
    .await
    .expect("start payment");
    let i_addr = serve_simulator(
        "127.0.0.1:0".parse().expect("addr"),
        inventory_router(SimServiceState::new("inventory", SimScenario::Baseline)),
        async move {
            let _ = rx_i.changed().await;
        },
    )
    .await
    .expect("start inventory");

    let c_url = format!("http://{c_addr}");
    let p_url = format!("http://{p_addr}");
    let i_url = format!("http://{i_addr}");

    // Register endpoints in SQLite.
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
    let ep_inv_list = make_endpoint(
        "inv-list",
        "inventory",
        HttpMethod::Get,
        "/products",
        &i_url,
    );
    let ep_inv_1 = make_endpoint(
        "inv-get-1",
        "inventory",
        HttpMethod::Get,
        "/products/sku_100",
        &i_url,
    );

    for ep in [
        &ep_users,
        &ep_user_1,
        &ep_pay_get,
        &ep_pay_post,
        &ep_inv_list,
        &ep_inv_1,
    ] {
        store.upsert_endpoint(ep, 1000).expect("register endpoint");
    }

    // 1. Observe Baseline across all endpoints (so every scenario has a stored baseline pair).
    let base_users = observer
        .observe(&ep_users, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("base users");
    let obs_c = observer
        .observe(&ep_user_1, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("obs c");
    assert_eq!(obs_c.status_code, Some(200));
    assert_eq!(obs_c.outcome, ObservationOutcome::Success);
    assert_eq!(obs_c.body_json.as_ref().unwrap()["name"], "Ada Lovelace");

    let base_pay_get = observer
        .observe(&ep_pay_get, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("base pay get");
    let obs_p = observer
        .observe(&ep_pay_post, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("obs p");
    assert_eq!(obs_p.status_code, Some(201));
    assert_eq!(obs_p.body_json.as_ref().unwrap()["amount_cents"], 2500);

    let obs_i = observer
        .observe(&ep_inv_1, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("obs i");
    assert_eq!(obs_i.status_code, Some(200));
    assert_eq!(obs_i.body_json.as_ref().unwrap()["stock_qty"], 0);

    let ctl = reqwest::Client::new();

    // Scenario 1: `name` renamed to `display_name`.
    switch_scenario(&ctl, &c_url, SimScenario::RenameNameToDisplayName).await;
    let s1 = observer
        .observe(&ep_user_1, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("s1");
    assert_eq!(
        s1.body_json.as_ref().unwrap()["display_name"],
        "Ada Lovelace"
    );
    assert!(s1.body_json.as_ref().unwrap().get("name").is_none());

    // Scenario 2: Required field `email` removed.
    switch_scenario(&ctl, &c_url, SimScenario::RequiredFieldRemoved).await;
    let s2 = observer
        .observe(&ep_user_1, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("s2");
    assert!(s2.body_json.as_ref().unwrap().get("email").is_none());

    // Scenario 3: JSON data type changed (`amount_cents` int -> string).
    switch_scenario(&ctl, &p_url, SimScenario::DataTypeChanged).await;
    let s3 = observer
        .observe(&ep_pay_get, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("s3");
    assert_eq!(s3.body_json.as_ref().unwrap()["amount_cents"], "2500");

    // Scenario 4: Default value changed (`currency` USD -> EUR; `stock_qty` 0 -> -1).
    switch_scenario(&ctl, &p_url, SimScenario::DefaultValueChanged).await;
    let s4 = observer
        .observe(&ep_pay_get, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("s4");
    assert_eq!(s4.body_json.as_ref().unwrap()["currency"], "EUR");

    // Scenario 5: Pagination behavior changed.
    switch_scenario(&ctl, &c_url, SimScenario::PaginationChanged).await;
    let s5 = observer
        .observe(&ep_users, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("s5");
    assert!(s5.body_json.as_ref().unwrap()["meta"]["cursor"].is_string());

    // Scenario 6: HTTP 429 rate limiting.
    switch_scenario(&ctl, &p_url, SimScenario::RateLimited429).await;
    let s6 = observer
        .observe(&ep_pay_post, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("s6");
    assert_eq!(s6.status_code, Some(429));
    assert_eq!(s6.outcome, ObservationOutcome::HttpError);
    assert_eq!(
        s6.sanitized_headers.get("retry-after").map(String::as_str),
        Some("30")
    );

    // Scenario 7: HTTP 503 service unavailable.
    switch_scenario(&ctl, &i_url, SimScenario::ServiceUnavailable503).await;
    let s7 = observer
        .observe(&ep_inv_1, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("s7");
    assert_eq!(s7.status_code, Some(503));
    assert_eq!(s7.outcome, ObservationOutcome::HttpError);

    // Scenario 8: Valid JSON with changed semantic meaning (`amount: 25.00` dollars).
    switch_scenario(&ctl, &p_url, SimScenario::SemanticMeaningChanged).await;
    let s8 = observer
        .observe(&ep_pay_get, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("s8");
    assert_eq!(s8.status_code, Some(200));
    assert_eq!(s8.body_json.as_ref().unwrap()["amount"], 25.0);

    // Verify baseline vs changed pairs retrieved from SQLite.
    let stored_base_users = store
        .get_observation(&base_users.observation_id)
        .expect("get")
        .expect("exists");
    let stored_s5 = store
        .get_observation(&s5.observation_id)
        .expect("get")
        .expect("exists");
    assert!(stored_base_users
        .body_json
        .as_ref()
        .unwrap()
        .get("items")
        .is_some());
    assert!(stored_s5.body_json.as_ref().unwrap().get("meta").is_some());

    let stored_base_pay = store
        .get_observation(&base_pay_get.observation_id)
        .expect("get")
        .expect("exists");
    let stored_s3 = store
        .get_observation(&s3.observation_id)
        .expect("get")
        .expect("exists");
    assert!(stored_base_pay.body_json.as_ref().unwrap()["amount_cents"].is_i64());
    assert!(stored_s3.body_json.as_ref().unwrap()["amount_cents"].is_string());

    // Reset all 3 services back to Baseline and verify concurrent observations + SQLite writes.
    switch_scenario(&ctl, &c_url, SimScenario::Baseline).await;
    switch_scenario(&ctl, &p_url, SimScenario::Baseline).await;
    switch_scenario(&ctl, &i_url, SimScenario::Baseline).await;

    let (r1, r2, r3, r4, r5, r6) = tokio::join!(
        observer.observe(&ep_user_1, BTreeMap::new(), None, BTreeMap::new()),
        observer.observe(&ep_pay_get, BTreeMap::new(), None, BTreeMap::new()),
        observer.observe(&ep_inv_1, BTreeMap::new(), None, BTreeMap::new()),
        observer.observe(&ep_user_1, BTreeMap::new(), None, BTreeMap::new()),
        observer.observe(&ep_pay_get, BTreeMap::new(), None, BTreeMap::new()),
        observer.observe(&ep_inv_1, BTreeMap::new(), None, BTreeMap::new()),
    );
    for res in [r1, r2, r3, r4, r5, r6] {
        let obs = res.expect("concurrent observe");
        assert_eq!(obs.outcome, ObservationOutcome::Success);
    }

    // Verify persistence & audit chain integrity.
    let all_obs = store.list_observations(None, 50).expect("list all");
    assert_eq!(all_obs.len(), 19);
    let fetched = store
        .get_observation(&s8.observation_id)
        .expect("get")
        .expect("exists");
    assert_eq!(fetched.service_name, "payment");
    assert!(audit.verify_chain().expect("verify audit chain") >= 20);

    let _ = tx.send(true);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn observer_enforces_ssrf_redaction_allowlist_and_json_depth() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p2_sec_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        allow_insecure_http_local: true,
        json_max_depth: 64,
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

    // Local server returning sensitive headers, secret JSON keys, and a depth-65 endpoint.
    let app = Router::new()
        .route(
            "/secrets",
            get(|| async {
                (
                    StatusCode::OK,
                    [
                        (header::SET_COOKIE, "session=super_secret_cookie"),
                        (header::CONTENT_TYPE, "application/json"),
                    ],
                    Json(json!({"user": "alice", "api_key": "sk_live_999"})),
                )
            }),
        )
        .route(
            "/deep",
            get(|| async {
                let mut s = "[".repeat(65);
                s.push('1');
                s.push_str(&"]".repeat(65));
                (
                    StatusCode::OK,
                    [(header::CONTENT_TYPE, "application/json")],
                    s,
                )
            }),
        )
        .route(
            "/malformed",
            get(|| async {
                (
                    StatusCode::OK,
                    [(header::CONTENT_TYPE, "application/json")],
                    "{broken_json:",
                )
            }),
        );

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let base = format!("http://{addr}");

    let ep_sec = make_endpoint("ep-sec", "sec-test", HttpMethod::Get, "/secrets", &base);
    let ep_deep = make_endpoint("ep-deep", "sec-test", HttpMethod::Get, "/deep", &base);
    let ep_malformed = make_endpoint(
        "ep-malformed",
        "sec-test",
        HttpMethod::Get,
        "/malformed",
        &base,
    );
    let ep_ssrf = make_endpoint(
        "ep-ssrf",
        "ssrf-test",
        HttpMethod::Get,
        "/latest/meta-data",
        "https://169.254.169.254",
    );

    for ep in [&ep_sec, &ep_deep, &ep_malformed, &ep_ssrf] {
        store.upsert_endpoint(ep, 1000).expect("upsert");
    }

    // 1. Secret header stripped and secret JSON field redacted.
    let obs_sec = observer
        .observe(&ep_sec, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("obs sec");
    assert!(!obs_sec.sanitized_headers.contains_key("set-cookie"));
    assert_eq!(obs_sec.body_json.as_ref().unwrap()["api_key"], "[REDACTED]");

    // 2. Depth 65 rejected safely with PayloadTooLarge outcome.
    let obs_deep = observer
        .observe(&ep_deep, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("obs deep");
    assert_eq!(obs_deep.outcome, ObservationOutcome::PayloadTooLarge);
    assert!(obs_deep.body_json.is_none());

    // 3. Malformed JSON handled safely with MalformedJson outcome.
    let obs_mal = observer
        .observe(&ep_malformed, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("obs malformed");
    assert_eq!(obs_mal.outcome, ObservationOutcome::MalformedJson);
    assert!(obs_mal.body_truncated);

    // 4. SSRF blocked and recorded.
    let obs_ssrf = observer
        .observe(&ep_ssrf, BTreeMap::new(), None, BTreeMap::new())
        .await
        .expect("obs ssrf");
    assert_eq!(obs_ssrf.outcome, ObservationOutcome::SsrfBlocked);

    assert!(audit.verify_chain().expect("verify audit chain") >= 5);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
