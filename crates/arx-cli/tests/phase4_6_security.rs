//! Phase 4.6 Adversarial Security Remediation Tests.
//! Proves SHA-256 integrity, regression-bound approval/activation, wildcard
//! rejection, i64->f64 precision boundaries, apply verification, and rollback
//! consistency cannot be bypassed.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::json;

use arx_adapter::{
    compute_ops_sha256, validate_adapter_spec, RegressionEngine, RestrictedTransformInterpreter,
};
use arx_cli::bootstrap_storage;
use arx_core::{
    AdapterId, AdapterLifecycleState, AdapterProposal, AdapterSafetyClass, AdapterSandbox,
    AdapterSpec, ApiEndpoint, ArxConfig, ArxError, EndpointId, HttpMethod, JsonPrimitive,
    RegressionReport, SandboxLimits, SnapshotId, TransformOp, ValidationStatus,
};

fn make_ep(id: &str) -> ApiEndpoint {
    ApiEndpoint {
        endpoint_id: EndpointId(id.to_string()),
        service_name: "sec-svc".to_string(),
        method: HttpMethod::Get,
        path_template: "/v1/item".to_string(),
        base_url: "https://api.example.com".to_string(),
        auth_profile: None,
        tags: BTreeMap::new(),
    }
}

fn make_proposal(
    ep_id: &str,
    adp_id: &str,
    version: u32,
    ops: Vec<TransformOp>,
) -> AdapterProposal {
    let sha = compute_ops_sha256(&ops).unwrap();
    AdapterProposal {
        spec: AdapterSpec {
            adapter_id: AdapterId(adp_id.to_string()),
            endpoint_id: EndpointId(ep_id.to_string()),
            from_snapshot_id: SnapshotId("s1".to_string()),
            to_snapshot_id: SnapshotId("s2".to_string()),
            transform_ops: ops,
            rollback_safe: true,
            validation_status: ValidationStatus::Pending,
            artifact_sha256: sha,
            generated_at_ms: 1000,
        },
        version,
        target_contract_hash: "h".to_string(),
        drift_event_ids: vec![],
        confidence: 0.96,
        safety_class: AdapterSafetyClass::Tier0LosslessResponse,
        lifecycle_state: AdapterLifecycleState::Proposed,
        approval_actor: None,
        approval_note: None,
        decision_at_ms: None,
        previous_adapter_id: None,
    }
}

#[test]
fn artifact_sha256_tampering_rejected_at_validation_execution_and_apply() {
    let ops = vec![TransformOp::RenameField {
        from_pointer: "/display_name".to_string(),
        to_pointer: "/name".to_string(),
    }];
    let valid_prop = make_proposal("ep-tamper", "adp-t1", 1, ops);
    assert!(validate_adapter_spec(&valid_prop.spec, SandboxLimits::default()).is_ok());

    // 1. Modified operation with old digest -> rejected by validator & interpreter.
    let mut tampered_ops = valid_prop.spec.clone();
    tampered_ops.transform_ops = vec![TransformOp::RenameField {
        from_pointer: "/evil".to_string(),
        to_pointer: "/name".to_string(),
    }];
    assert!(validate_adapter_spec(&tampered_ops, SandboxLimits::default()).is_err());
    let interp = RestrictedTransformInterpreter;
    assert!(interp
        .apply(
            &tampered_ops,
            &json!({"evil": "x"}),
            SandboxLimits::default()
        )
        .is_err());

    // 2. Modified digest -> rejected.
    let mut bad_sha = valid_prop.spec.clone();
    bad_sha.artifact_sha256 = "f".repeat(64);
    assert!(validate_adapter_spec(&bad_sha, SandboxLimits::default()).is_err());

    // 3. Different operation ordering produces distinct SHA-256.
    let ops_a = vec![
        TransformOp::RenameField {
            from_pointer: "/a".to_string(),
            to_pointer: "/b".to_string(),
        },
        TransformOp::RenameField {
            from_pointer: "/c".to_string(),
            to_pointer: "/d".to_string(),
        },
    ];
    let ops_b = vec![ops_a[1].clone(), ops_a[0].clone()];
    assert_ne!(
        compute_ops_sha256(&ops_a).unwrap(),
        compute_ops_sha256(&ops_b).unwrap()
    );
}

#[test]
fn approval_and_apply_cannot_bypass_regression_or_tampering() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p46_sec_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        ..ArxConfig::default()
    };
    let (store, _) = bootstrap_storage(&cfg).unwrap();
    let ep = make_ep("ep-bypass");
    store.upsert_endpoint(&ep, 1000).unwrap();

    let prop = make_proposal(
        "ep-bypass",
        "adp-b1",
        1,
        vec![TransformOp::RenameField {
            from_pointer: "/display_name".to_string(),
            to_pointer: "/name".to_string(),
        }],
    );
    store
        .save_adapter_proposal(&prop, "cli", None, 1000)
        .unwrap();
    store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Validating,
            "cli",
            None,
            1001,
        )
        .unwrap();
    store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Validated,
            "cli",
            None,
            1002,
        )
        .unwrap();

    // 1. Approval without regression -> MUST FAIL.
    assert!(store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Approved,
            "op",
            None,
            1003
        )
        .is_err());

    // 2. Approval with FAILED regression -> MUST FAIL.
    let failed_reg = RegressionReport {
        adapter_id: prop.spec.adapter_id.clone(),
        version: 1,
        artifact_sha256: prop.spec.artifact_sha256.clone(),
        consumer_schema_ref: "sha256:abc".to_string(),
        baseline_fixture_count: 1,
        passed: false,
        total_cases: 1,
        passed_cases: 0,
        failed_cases: 1,
        cases: vec![],
        executed_at_ms: 1003,
    };
    store.save_regression_report(&failed_reg).unwrap();
    assert!(store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Approved,
            "op",
            None,
            1004
        )
        .is_err());

    // 3. Approval with STALE regression (wrong SHA-256 or wrong version) -> MUST FAIL.
    let stale_reg = RegressionReport {
        adapter_id: prop.spec.adapter_id.clone(),
        version: 1,
        artifact_sha256: "a".repeat(64),
        consumer_schema_ref: "sha256:abc".to_string(),
        baseline_fixture_count: 1,
        passed: true,
        total_cases: 1,
        passed_cases: 1,
        failed_cases: 0,
        cases: vec![],
        executed_at_ms: 1005,
    };
    store.save_regression_report(&stale_reg).unwrap();
    assert!(store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Approved,
            "op",
            None,
            1006
        )
        .is_err());

    // 4. Matching passed regression -> Approve & Activate succeed, and verify_active_adapter_ready passes.
    let schema = json!({"type": "object", "required": ["name"]});
    let good_reg = RegressionEngine::run(
        &prop,
        &schema,
        &[json!({"name": "Ada"})],
        &[json!({"display_name": "Ada"})],
        1007,
    );
    assert!(good_reg.passed);
    store.save_regression_report(&good_reg).unwrap();
    store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Approved,
            "op",
            None,
            1008,
        )
        .unwrap();
    store
        .transition_adapter_state(
            &prop.spec.adapter_id,
            AdapterLifecycleState::Active,
            "op",
            None,
            1009,
        )
        .unwrap();
    assert!(store.verify_active_adapter_ready(&ep.endpoint_id).is_ok());

    // 5. Rollback leaves no active adapter; verify_active_adapter_ready fails; repeated rollback returns NotFound.
    store
        .rollback_active_adapter(&ep.endpoint_id, "op", "revert", 1010)
        .unwrap();
    assert!(store.verify_active_adapter_ready(&ep.endpoint_id).is_err());
    assert!(matches!(
        store.rollback_active_adapter(&ep.endpoint_id, "op", "repeat", 1011),
        Err(ArxError::NotFound(_))
    ));

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn wildcard_pointers_and_i64_precision_boundaries_are_enforced() {
    // 1. Array wildcards `[*]` or bracket notation explicitly rejected.
    let wildcard_prop = make_proposal(
        "ep-w",
        "adp-w",
        1,
        vec![TransformOp::RenameField {
            from_pointer: "/items[*]/old".to_string(),
            to_pointer: "/items[*]/new".to_string(),
        }],
    );
    assert!(validate_adapter_spec(&wildcard_prop.spec, SandboxLimits::default()).is_err());

    // 2. Int -> Float precision boundaries (|i| <= 2^53).
    let coerce_prop = make_proposal(
        "ep-p",
        "adp-p",
        1,
        vec![TransformOp::CoerceChecked {
            pointer: "/val".to_string(),
            from_type: JsonPrimitive::Int,
            to_type: JsonPrimitive::Float,
        }],
    );
    let interp = RestrictedTransformInterpreter;
    let limits = SandboxLimits::default();

    for exact in [0i64, -1, 9_007_199_254_740_992, -9_007_199_254_740_992] {
        assert!(
            interp
                .apply(&coerce_prop.spec, &json!({"val": exact}), limits)
                .is_ok(),
            "expected {exact} to succeed"
        );
    }
    for lossy in [
        9_007_199_254_740_993i64,
        -9_007_199_254_740_993,
        i64::MAX,
        i64::MIN,
    ] {
        assert!(
            interp
                .apply(&coerce_prop.spec, &json!({"val": lossy}), limits)
                .is_err(),
            "expected {lossy} to be rejected"
        );
    }
}

#[test]
fn concurrent_activation_and_rollback_maintain_consistency() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_p46_conc_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let cfg = ArxConfig {
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        ..ArxConfig::default()
    };
    let (store, _) = bootstrap_storage(&cfg).unwrap();
    let ep = make_ep("ep-conc-rb");
    store.upsert_endpoint(&ep, 1000).unwrap();

    let schema = json!({"type": "object", "required": ["b"]});
    let mut ids = Vec::new();
    for v in 1..=3 {
        let p = make_proposal(
            "ep-conc-rb",
            &format!("adp-cr-{v}"),
            v,
            vec![TransformOp::RenameField {
                from_pointer: "/a".to_string(),
                to_pointer: "/b".to_string(),
            }],
        );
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
        let reg = RegressionEngine::run(&p, &schema, &[json!({"b": 1})], &[json!({"a": 1})], 1001);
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
                    "op",
                    None,
                    2000,
                );
            });
        }
        let st_rb = Arc::clone(&store);
        let ep_id = ep.endpoint_id.clone();
        s.spawn(move || {
            let _ = st_rb.rollback_active_adapter(&ep_id, "op", "concurrent_rb", 2001);
        });
    });

    // State must remain valid and consistent: either 0 or 1 active adapter, and verify_active_adapter_ready agrees.
    let active = store.active_adapter_for_endpoint(&ep.endpoint_id).unwrap();
    if active.is_some() {
        assert!(store.verify_active_adapter_ready(&ep.endpoint_id).is_ok());
    }
    let hist = store.list_adapter_history(&ep.endpoint_id).unwrap();
    assert!(!hist.is_empty());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
