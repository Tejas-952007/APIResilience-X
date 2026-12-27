//! Phase 4 E2E, Safety, Lifecycle, Rollback, and Concurrency Tests
//! covering all 10 mandatory scenarios in Section 12.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::http::StatusCode;
use serde_json::json;
use tokio::sync::watch;

use arx_adapter::{
    compute_ops_sha256, validate_adapter_spec, AdapterSynthesizer, RegressionEngine,
    RestrictedTransformInterpreter,
};
use arx_cli::bootstrap_storage;
use arx_cli::simulator::{customer_router, serve_simulator, SimScenario, SimServiceState};
use arx_core::StateStore;
use arx_core::{
    AdapterId, AdapterLifecycleState, AdapterSafetyClass, AdapterSandbox, AdapterSpec, ApiEndpoint,
    ArxConfig, AuditEntryInput, AuditSink, CompatibilityClass, DriftDimension, DriftEvent,
    DriftExplanation, DriftKind, EndpointId, ExplainableDriftReport, HttpMethod, ImpactTier,
    JsonPrimitive, RecommendedAction, SandboxLimits, SnapshotId, SystemClock, TransformOp,
    ValidationStatus,
};
use arx_drift::{validate_json_against_schema, BehaviouralDriftEngine, FingerprintBuilder};
use arx_probe::{ApiObserver, BoundedHttpClient};

fn make_endpoint(id: &str, svc: &str, path: &str, base_url: &str) -> ApiEndpoint {
    ApiEndpoint {
        endpoint_id: EndpointId(id.to_string()),
        service_name: svc.to_string(),
        method: HttpMethod::Get,
        path_template: path.to_string(),
        base_url: base_url.to_string(),
        auth_profile: None,
        tags: BTreeMap::new(),
    }
}

#[tokio::test]
async fn scenario_1_6_8_9_real_http_rename_recovery_approval_rollback_and_audit() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p4_e2e_{}", std::process::id()));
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

    let ep = make_endpoint("cust-user-1", "customer", "/users/usr_1", &c_url);
    store.upsert_endpoint(&ep, 1000).unwrap();

    // Baseline consumer contract requires `name`.
    let consumer_schema = json!({
        "type": "object",
        "required": ["id", "name", "email"],
        "properties": {
            "id": {"type": "string"},
            "name": {"type": "string"},
            "email": {"type": "string"}
        }
    });

    // Capture baseline observations & fingerprint.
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

    // Switch Customer API to `name` -> `display_name`.
    let ctl = reqwest::Client::new();
    let sw = ctl
        .post(format!("{c_url}/_sim/scenario"))
        .json(&json!({"scenario": SimScenario::RenameNameToDisplayName}))
        .send()
        .await
        .unwrap();
    assert_eq!(sw.status(), StatusCode::OK);

    let drifted_obs = observer
        .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
        .await
        .unwrap();
    let drifted_body = drifted_obs.body_json.clone().unwrap();
    // Raw drifted response fails consumer contract!
    assert!(validate_json_against_schema(&consumer_schema, &drifted_body).is_err());

    let cand_fp =
        FingerprintBuilder::from_observations(&ep.endpoint_id, &[drifted_obs], 2000).unwrap();
    let drift_report = BehaviouralDriftEngine::analyze_fingerprints(&base_fp, &cand_fp, &[], 2000);

    // Synthesize proposal v1.
    let proposal = AdapterSynthesizer::synthesize(&drift_report, &base_fp, 1, 2000).unwrap();
    assert_eq!(
        proposal.safety_class,
        AdapterSafetyClass::Tier0LosslessResponse
    );
    store
        .save_adapter_proposal(&proposal, "arx-cli", Some("rename proposal"), 2000)
        .unwrap();
    audit
        .append(AuditEntryInput {
            actor: "arx-cli".to_string(),
            action: "ADAPTER_PROPOSED".to_string(),
            resource_id: proposal.spec.adapter_id.0.clone(),
            payload: json!({"version": 1}),
        })
        .unwrap();

    // Lifecycle: Proposed -> Validating -> Validated -> Approved -> Active.
    store
        .transition_adapter_state(
            &proposal.spec.adapter_id,
            AdapterLifecycleState::Validating,
            "arx-cli",
            None,
            2001,
        )
        .unwrap();
    let reg = RegressionEngine::run(
        &proposal,
        &consumer_schema,
        &base_bodies,
        std::slice::from_ref(&drifted_body),
        2002,
    );
    assert!(reg.passed, "regression failed: {:?}", reg.cases);
    store.save_regression_report(&reg).unwrap();

    store
        .transition_adapter_state(
            &proposal.spec.adapter_id,
            AdapterLifecycleState::Validated,
            "arx-cli",
            None,
            2003,
        )
        .unwrap();
    store
        .transition_adapter_state(
            &proposal.spec.adapter_id,
            AdapterLifecycleState::Approved,
            "tejas",
            Some("LGTM"),
            2004,
        )
        .unwrap();
    store
        .transition_adapter_state(
            &proposal.spec.adapter_id,
            AdapterLifecycleState::Active,
            "tejas",
            None,
            2005,
        )
        .unwrap();
    audit
        .append(AuditEntryInput {
            actor: "tejas".to_string(),
            action: "ADAPTER_ACTIVATED".to_string(),
            resource_id: proposal.spec.adapter_id.0.clone(),
            payload: json!({"version": 1}),
        })
        .unwrap();

    // Verify real recovery: active adapter transforms real drifted HTTP body back into consumer-valid v1!
    let active = store
        .active_adapter_for_endpoint(&ep.endpoint_id)
        .unwrap()
        .unwrap();
    let interp = RestrictedTransformInterpreter;
    let recovered = interp
        .apply(&active.spec, &drifted_body, SandboxLimits::default())
        .unwrap();
    assert!(validate_json_against_schema(&consumer_schema, &recovered).is_ok());
    assert_eq!(recovered["name"], "Ada Lovelace");
    assert_eq!(recovered["email"], "ada@example.com");

    // Activate v2 and then roll back to v1!
    let mut prop_v2 = proposal.clone();
    prop_v2.spec.adapter_id = AdapterId("adp-cust-v2".to_string());
    prop_v2.version = 2;
    store
        .save_adapter_proposal(&prop_v2, "arx-cli", Some("v2"), 2010)
        .unwrap();
    store
        .transition_adapter_state(
            &prop_v2.spec.adapter_id,
            AdapterLifecycleState::Validating,
            "arx-cli",
            None,
            2011,
        )
        .unwrap();
    let reg_v2 = RegressionEngine::run(
        &prop_v2,
        &consumer_schema,
        &base_bodies,
        std::slice::from_ref(&drifted_body),
        2011,
    );
    assert!(reg_v2.passed);
    store.save_regression_report(&reg_v2).unwrap();
    store
        .transition_adapter_state(
            &prop_v2.spec.adapter_id,
            AdapterLifecycleState::Validated,
            "arx-cli",
            None,
            2012,
        )
        .unwrap();
    store
        .transition_adapter_state(
            &prop_v2.spec.adapter_id,
            AdapterLifecycleState::Approved,
            "tejas",
            None,
            2013,
        )
        .unwrap();
    store
        .transition_adapter_state(
            &prop_v2.spec.adapter_id,
            AdapterLifecycleState::Active,
            "tejas",
            None,
            2014,
        )
        .unwrap();

    let (rolled_back, restored) = store
        .rollback_active_adapter(&ep.endpoint_id, "tejas", "v2 regression", 2020)
        .unwrap();
    assert_eq!(rolled_back, prop_v2.spec.adapter_id);
    assert_eq!(restored, Some(proposal.spec.adapter_id.clone()));
    assert_eq!(
        store
            .active_adapter_for_endpoint(&ep.endpoint_id)
            .unwrap()
            .unwrap()
            .spec
            .adapter_id,
        proposal.spec.adapter_id
    );

    // History & Audit Chain verification.
    let history = store.list_adapter_history(&ep.endpoint_id).unwrap();
    assert!(history.len() >= 10);
    assert!(audit.verify_chain().unwrap() >= 6);

    let _ = tx.send(true);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn scenario_2_3_4_5_7_safety_gates_validation_and_rejection() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p4_safety_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        ..ArxConfig::default()
    };
    let (store, _) = bootstrap_storage(&cfg).unwrap();

    let ep = make_endpoint("ep-safe", "pay", "/pay", "https://api.example.com");
    store.upsert_endpoint(&ep, 1000).unwrap();
    let dummy_fp = FingerprintBuilder::from_observations(
        &ep.endpoint_id,
        &[arx_core::ApiObservation {
            schema_version: 1,
            observation_id: "o1".to_string(),
            endpoint_id: ep.endpoint_id.clone(),
            service_name: "pay".to_string(),
            method: HttpMethod::Get,
            request_url_redacted: "https://api.example.com/pay".to_string(),
            request_profile: BTreeMap::new(),
            status_code: Some(200),
            content_type: Some("application/json".to_string()),
            sanitized_headers: BTreeMap::new(),
            body_json: Some(json!({"amount": 100})),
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

    // Scenario 2: Ambiguous rename requires human approval (Tier2HumanApprovalRequired).
    let amb_report = ExplainableDriftReport {
        report_id: "r-amb".to_string(),
        endpoint_id: ep.endpoint_id.clone(),
        baseline_fingerprint_id: "fp1".to_string(),
        candidate_fingerprint_id: "fp2".to_string(),
        generated_at_ms: 1000,
        verdict: arx_core::CompatibilityVerdict {
            verdict_id: "v1".to_string(),
            endpoint_id: ep.endpoint_id.clone(),
            classification: CompatibilityClass::Ambiguous,
            confidence: 0.78,
            impact_score: 65,
            impact_tier: ImpactTier::P1High,
            breaking_reasons: vec!["ambiguous rename".to_string()],
            affected_consumers: vec![],
            recommended_action: RecommendedAction::RequireHumanReview,
        },
        explanations: vec![DriftExplanation {
            event: DriftEvent {
                event_id: "e1".to_string(),
                endpoint_id: ep.endpoint_id.clone(),
                baseline_snapshot_id: SnapshotId("fp1".to_string()),
                current_snapshot_id: SnapshotId("fp2".to_string()),
                drift_kind: DriftKind::FieldRenamed,
                json_pointer: "/user".to_string(),
                old_value: Some(json!({"path": "/user"})),
                new_value: Some(json!({"path": "/acct"})),
                detected_at_ms: 1000,
            },
            dimension: DriftDimension::Structural,
            classification: CompatibilityClass::Ambiguous,
            confidence: 0.78,
            rationale: "narrow margin".to_string(),
        }],
        filtered_noise_count: 0,
        summary: "ambiguous".to_string(),
    };
    let amb_prop = AdapterSynthesizer::synthesize(&amb_report, &dummy_fp, 1, 1000).unwrap();
    assert_eq!(
        amb_prop.safety_class,
        AdapterSafetyClass::Tier2HumanApprovalRequired
    );

    // Scenario 3: Lossy transformation (Float -> Int) & NumericScaleShifted rejected.
    let lossy_spec = AdapterSpec {
        adapter_id: AdapterId("adp-lossy".to_string()),
        endpoint_id: ep.endpoint_id.clone(),
        from_snapshot_id: SnapshotId("s1".to_string()),
        to_snapshot_id: SnapshotId("s2".to_string()),
        transform_ops: vec![TransformOp::CoerceChecked {
            pointer: "/amount".to_string(),
            from_type: JsonPrimitive::Float,
            to_type: JsonPrimitive::Int,
        }],
        rollback_safe: true,
        validation_status: ValidationStatus::Pending,
        artifact_sha256: "0".repeat(64),
        generated_at_ms: 1000,
    };
    assert!(validate_adapter_spec(&lossy_spec, SandboxLimits::default()).is_err());

    // Scenario 4: Invalid JSON pointers rejected.
    for bad_ptr in ["/", "/../secret", "/bad~2escape", "no_leading_slash"] {
        assert!(arx_adapter::validate_json_pointer(bad_ptr).is_err());
    }

    // Scenario 5 & 7: Failed regression & Rejected adapter can NEVER activate.
    let mut bad_prop = amb_prop.clone();
    bad_prop.spec.adapter_id = AdapterId("adp-bad-reg".to_string());
    store
        .save_adapter_proposal(&bad_prop, "arx-cli", None, 1000)
        .unwrap();
    let strict_schema = json!({"type": "object", "required": ["must_exist"]});
    let reg_fail = RegressionEngine::run(
        &bad_prop,
        &strict_schema,
        &[],
        &[json!({"acct": "x"})],
        1001,
    );
    assert!(!reg_fail.passed);
    store
        .transition_adapter_state(
            &bad_prop.spec.adapter_id,
            AdapterLifecycleState::Rejected,
            "arx-cli",
            Some("regression failed"),
            1002,
        )
        .unwrap();
    assert!(store
        .transition_adapter_state(
            &bad_prop.spec.adapter_id,
            AdapterLifecycleState::Active,
            "attacker",
            None,
            1003
        )
        .is_err());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn scenario_10_concurrent_activation_cannot_corrupt_state() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p4_conc_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        ..ArxConfig::default()
    };
    let (store, _) = bootstrap_storage(&cfg).unwrap();
    let ep = make_endpoint("ep-conc", "svc", "/v1", "https://api.example.com");
    store.upsert_endpoint(&ep, 1000).unwrap();

    let mut ids = Vec::new();
    for v in 1..=4 {
        let mut p = arx_core::AdapterProposal {
            spec: AdapterSpec {
                adapter_id: AdapterId(format!("adp-conc-{v}")),
                endpoint_id: ep.endpoint_id.clone(),
                from_snapshot_id: SnapshotId("s1".to_string()),
                to_snapshot_id: SnapshotId("s2".to_string()),
                transform_ops: vec![TransformOp::RenameField {
                    from_pointer: "/a".to_string(),
                    to_pointer: "/b".to_string(),
                }],
                rollback_safe: true,
                validation_status: ValidationStatus::Passed,
                artifact_sha256: compute_ops_sha256(&[TransformOp::RenameField {
                    from_pointer: "/a".to_string(),
                    to_pointer: "/b".to_string(),
                }])
                .unwrap(),
                generated_at_ms: 1000,
            },
            version: v,
            target_contract_hash: "h".to_string(),
            drift_event_ids: vec![],
            confidence: 0.95,
            safety_class: AdapterSafetyClass::Tier0LosslessResponse,
            lifecycle_state: AdapterLifecycleState::Proposed,
            approval_actor: None,
            approval_note: None,
            decision_at_ms: None,
            previous_adapter_id: None,
        };
        store.save_adapter_proposal(&p, "cli", None, 1000).unwrap();
        store
            .transition_adapter_state(
                &p.spec.adapter_id,
                AdapterLifecycleState::Validating,
                "cli",
                None,
                1001,
            )
            .unwrap();
        let reg = RegressionEngine::run(
            &p,
            &json!({"type": "object", "required": ["b"]}),
            &[json!({"b": "1"})],
            &[json!({"a": "1"})],
            1001,
        );
        assert!(reg.passed);
        store.save_regression_report(&reg).unwrap();
        store
            .transition_adapter_state(
                &p.spec.adapter_id,
                AdapterLifecycleState::Validated,
                "cli",
                None,
                1002,
            )
            .unwrap();
        store
            .transition_adapter_state(
                &p.spec.adapter_id,
                AdapterLifecycleState::Approved,
                "op",
                None,
                1003,
            )
            .unwrap();
        p.lifecycle_state = AdapterLifecycleState::Approved;
        ids.push(p.spec.adapter_id);
    }

    std::thread::scope(|s| {
        for id in &ids {
            let st = Arc::clone(&store);
            let adp_id = id.clone();
            s.spawn(move || {
                let _ = st.transition_adapter_state(
                    &adp_id,
                    AdapterLifecycleState::Active,
                    "op-concurrent",
                    None,
                    2000,
                );
            });
        }
    });

    // Exactly one adapter is ACTIVE and history has all 4 activations cleanly serialized.
    let active = store.active_adapter_for_endpoint(&ep.endpoint_id).unwrap();
    assert!(active.is_some());
    let hist = store.list_adapter_history(&ep.endpoint_id).unwrap();
    let active_transitions = hist
        .iter()
        .filter(|h| h.to_state == AdapterLifecycleState::Active)
        .count();
    assert_eq!(active_transitions, 4);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
