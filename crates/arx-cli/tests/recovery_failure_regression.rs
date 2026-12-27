//! Regression tests for recovery failure investigation (clean vs contaminated baseline).

use std::collections::BTreeMap;

use serde_json::json;

use arx_adapter::AdapterSynthesizer;
use arx_core::{ApiObservation, DriftKind, EndpointId, ObservationOutcome};
use arx_drift::{BehaviouralDriftEngine, FingerprintBuilder};

fn make_obs(id: &str, ep: &str, body: serde_json::Value, ts: i64) -> ApiObservation {
    ApiObservation {
        schema_version: 1,
        observation_id: id.to_string(),
        endpoint_id: EndpointId(ep.to_string()),
        service_name: "customer".to_string(),
        method: arx_core::HttpMethod::Get,
        request_url_redacted: "http://127.0.0.1:9101/users/usr_1".to_string(),
        request_profile: BTreeMap::new(),
        status_code: Some(200),
        content_type: Some("application/json".to_string()),
        sanitized_headers: BTreeMap::new(),
        body_json: Some(body),
        body_truncated: false,
        latency_ms: 2,
        observed_at_ms: ts,
        outcome: ObservationOutcome::Success,
        error_class: None,
        error_message: None,
    }
}

#[test]
fn clean_baseline_detects_name_to_display_name_and_synthesizes_adapter() {
    let ep = EndpointId("cust-user-1".to_string());
    let base_obs = vec![
        make_obs(
            "o1",
            "cust-user-1",
            json!({"id":"usr_1","name":"Ada Lovelace","email":"ada@example.com"}),
            1000,
        ),
        make_obs(
            "o2",
            "cust-user-1",
            json!({"id":"usr_1","name":"Ada Lovelace","email":"ada@example.com"}),
            2000,
        ),
    ];
    let baseline = FingerprintBuilder::from_observations(&ep, &base_obs, 2500).expect("baseline");

    let cand_obs = vec![make_obs(
        "o3",
        "cust-user-1",
        json!({"id":"usr_1","display_name":"Ada Lovelace","email":"ada@example.com"}),
        3000,
    )];
    let candidate = FingerprintBuilder::from_observations(&ep, &cand_obs, 3500).expect("candidate");

    let report = BehaviouralDriftEngine::analyze_fingerprints(&baseline, &candidate, &[], 4000);
    assert!(
        report
            .explanations
            .iter()
            .any(|e| e.event.drift_kind == DriftKind::FieldRenamed
                && e.event.json_pointer == "/name"),
        "expected FieldRenamed on /name, got {:?}",
        report.explanations
    );

    let proposal = AdapterSynthesizer::synthesize(&report, &baseline, 1, 4100)
        .expect("clean rename must synthesize adapter");
    assert!(!proposal.spec.transform_ops.is_empty());
}

#[test]
fn contaminated_baseline_rejects_synthesis_with_missing_field_no_safe_default() {
    let ep = EndpointId("cust-user-1".to_string());
    // Simulates saving baseline AFTER a drifted observation was already captured
    let mixed_obs = vec![
        make_obs(
            "o3",
            "cust-user-1",
            json!({"id":"usr_1","display_name":"Ada Lovelace","email":"ada@example.com"}),
            3000,
        ),
        make_obs(
            "o2",
            "cust-user-1",
            json!({"id":"usr_1","name":"Ada Lovelace","email":"ada@example.com"}),
            2000,
        ),
        make_obs(
            "o1",
            "cust-user-1",
            json!({"id":"usr_1","name":"Ada Lovelace","email":"ada@example.com"}),
            1000,
        ),
    ];
    let contaminated =
        FingerprintBuilder::from_observations(&ep, &mixed_obs, 3500).expect("contaminated");
    let cand_obs = vec![mixed_obs[0].clone()];
    let candidate = FingerprintBuilder::from_observations(&ep, &cand_obs, 3600).expect("candidate");

    let report = BehaviouralDriftEngine::analyze_fingerprints(&contaminated, &candidate, &[], 4000);
    let err = AdapterSynthesizer::synthesize(&report, &contaminated, 1, 4100)
        .expect_err("contaminated baseline must reject synthesis safely");
    assert!(err.to_string().contains("MISSING_FIELD_NO_SAFE_DEFAULT"));
}

#[test]
fn actual_field_removal_and_incompatible_type_names_are_rejected() {
    let ep = EndpointId("cust-user-1".to_string());
    let base_obs = vec![make_obs(
        "o1",
        "cust-user-1",
        json!({"id":"usr_1","name":"Ada Lovelace","email":"ada@example.com","age":36}),
        1000,
    )];
    let baseline = FingerprintBuilder::from_observations(&ep, &base_obs, 1500).expect("baseline");

    // /email removed without replacement; /age replaced by string /age_label (incompatible type)
    let cand_obs = vec![make_obs(
        "o2",
        "cust-user-1",
        json!({"id":"usr_1","name":"Ada Lovelace","age_label":"thirty-six"}),
        2000,
    )];
    let candidate = FingerprintBuilder::from_observations(&ep, &cand_obs, 2500).expect("candidate");

    let report = BehaviouralDriftEngine::analyze_fingerprints(&baseline, &candidate, &[], 3000);
    let err = AdapterSynthesizer::synthesize(&report, &baseline, 1, 3100)
        .expect_err("true removal / incompatible type must be rejected");
    let msg = err.to_string();
    assert!(
        msg.contains("HARD_BREAKING") || msg.contains("MISSING_FIELD_NO_SAFE_DEFAULT"),
        "unexpected rejection message: {msg}"
    );
}

#[test]
fn wrong_endpoint_observation_cannot_synthesize_or_recover_customer_endpoint() {
    let ep_a = EndpointId("cust-user-1".to_string());
    let base_obs = vec![make_obs(
        "o1",
        "cust-user-1",
        json!({"id":"usr_1","name":"Ada Lovelace","email":"ada@example.com"}),
        1000,
    )];
    let baseline = FingerprintBuilder::from_observations(&ep_a, &base_obs, 1500).expect("baseline");

    let obs_b = vec![make_obs(
        "o2",
        "pay-order-1",
        json!({"id":"pay_1","amount_cents":2500}),
        2000,
    )];
    let wrong_cand = FingerprintBuilder::from_observations(&ep_a, &obs_b, 2500).expect("cand");
    let report = BehaviouralDriftEngine::analyze_fingerprints(&baseline, &wrong_cand, &[], 3000);
    let err = AdapterSynthesizer::synthesize(&report, &baseline, 1, 3100)
        .expect_err("wrong-endpoint payload must not synthesize a customer adapter");
    let msg = err.to_string();
    assert!(
        msg.contains("HARD_BREAKING") || msg.contains("MISSING_FIELD_NO_SAFE_DEFAULT"),
        "unexpected rejection message: {msg}"
    );
}
