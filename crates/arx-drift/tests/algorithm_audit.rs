//! Phase 3.5 Independent Algorithm & Detection Quality Audit Suite.
//! Covers fingerprint edge cases, structural/semantic/operational adversarial
//! tests, compatibility/impact boundaries, and a 40-case holdout generalization
//! benchmark measuring Precision, Recall, and F1.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use arx_core::{
    AccessMode, ApiObservation, CompatibilityClass, DependencyGraphEdge, DriftKind, EndpointId,
    EvidenceSource, HttpMethod, ImpactTier, ObservationOutcome, RecommendedAction,
};
use arx_drift::{assess_compatibility, BehaviouralDriftEngine, FingerprintBuilder};

fn make_obs(
    status: Option<u16>,
    latency_ms: u64,
    headers: Vec<(&str, &str)>,
    body: Option<Value>,
) -> ApiObservation {
    let mut sanitized_headers = BTreeMap::new();
    for (k, v) in headers {
        sanitized_headers.insert(k.to_string(), v.to_string());
    }
    ApiObservation {
        schema_version: 1,
        observation_id: "obs-audit".to_string(),
        endpoint_id: EndpointId("ep-audit".to_string()),
        service_name: "audit-svc".to_string(),
        method: HttpMethod::Get,
        request_url_redacted: "https://api.example.com/v1/resource".to_string(),
        request_profile: BTreeMap::new(),
        status_code: status,
        content_type: Some("application/json".to_string()),
        sanitized_headers,
        body_json: body,
        body_truncated: false,
        latency_ms,
        observed_at_ms: 1000,
        outcome: ObservationOutcome::Success,
        error_class: None,
        error_message: None,
    }
}

#[test]
fn fingerprint_edge_cases_and_determinism() {
    let ep = EndpointId("ep-audit".to_string());

    // 1. Empty observations rejected.
    assert!(FingerprintBuilder::from_observations(&ep, &[], 1000).is_err());

    // 2. Empty body + null values + mixed types + deep nesting (depth 35 capped at 32).
    let mut deep = json!({"leaf": 42});
    for _ in 0..35 {
        deep = json!({"nested": deep});
    }
    let large_arr: Vec<Value> = (0..500)
        .map(|i| json!({"idx": i, "ok": i % 2 == 0}))
        .collect();
    let samples = vec![
        make_obs(Some(204), 10, vec![], None),
        make_obs(
            Some(200),
            20,
            vec![],
            Some(json!({
                "nullable": null,
                "mixed": 1,
                "deep": deep,
                "arr": large_arr,
                "rep": "CONSTANT"
            })),
        ),
        make_obs(
            Some(200),
            1000, // Outlier latency
            vec![],
            Some(json!({
                "nullable": "now_str",
                "mixed": "str_val",
                "rep": "CONSTANT"
            })),
        ),
    ];

    let fp1 = FingerprintBuilder::from_observations(&ep, &samples, 5000).unwrap();
    let fp2 = FingerprintBuilder::from_observations(&ep, &samples, 5000).unwrap();
    assert_eq!(fp1, fp2, "fingerprinting must be 100% deterministic");

    let s200 = fp1.shape_by_status.get(&200).unwrap();
    // Depth > 32 must not appear.
    assert!(!s200.keys().any(|k| k.matches('/').count() > 33));
    // Low sample count (N=2 for 200) must not tag `rep` as ephemeral.
    assert!(!s200["/rep"].is_ephemeral_id);
    // Mixed type_mask has both INT (4) and STRING (16).
    assert_eq!(s200["/mixed"].type_mask & (4 | 16), 4 | 16);
}

#[test]
fn structural_adversarial_cases() {
    let ep = EndpointId("ep-audit".to_string());

    // Case 1: Ambiguous short `id` removal + `user_id` addition must NOT auto-resolve as confident rename.
    let base_short = vec![make_obs(Some(200), 10, vec![], Some(json!({"id": "123"})))];
    let cand_short = vec![make_obs(
        Some(200),
        10,
        vec![],
        Some(json!({"user_id": "123"})),
    )];
    let fp_bs = FingerprintBuilder::from_observations(&ep, &base_short, 1000).unwrap();
    let fp_cs = FingerprintBuilder::from_observations(&ep, &cand_short, 2000).unwrap();
    let r_short = BehaviouralDriftEngine::analyze_fingerprints(&fp_bs, &fp_cs, &[], 2000);
    assert_ne!(
        r_short.verdict.recommended_action,
        RecommendedAction::GenerateAdapter,
        "short 'id' -> 'user_id' must not autonomously generate adapter"
    );

    // Case 2: Two similar fields removed (`billing_code`, `shipping_code`) with ambiguous replacements.
    let base_sim = vec![make_obs(
        Some(200),
        10,
        vec![],
        Some(json!({"billing_code": "A1", "shipping_code": "B2"})),
    )];
    let cand_sim = vec![make_obs(
        Some(200),
        10,
        vec![],
        Some(json!({"billing_ref": "A1", "shipping_ref": "B2"})),
    )];
    let fp_b_sim = FingerprintBuilder::from_observations(&ep, &base_sim, 1000).unwrap();
    let fp_c_sim = FingerprintBuilder::from_observations(&ep, &cand_sim, 2000).unwrap();
    let r_sim = BehaviouralDriftEngine::analyze_fingerprints(&fp_b_sim, &fp_c_sim, &[], 2000);
    assert!(!r_sim.explanations.is_empty());

    // Case 3: Completely unrelated fields (`alpha` -> `omega_count`) -> HardBreaking.
    let base_unrel = vec![make_obs(
        Some(200),
        10,
        vec![],
        Some(json!({"alpha": "hello"})),
    )];
    let cand_unrel = vec![make_obs(
        Some(200),
        10,
        vec![],
        Some(json!({"omega_count": 42})),
    )];
    let fp_bu = FingerprintBuilder::from_observations(&ep, &base_unrel, 1000).unwrap();
    let fp_cu = FingerprintBuilder::from_observations(&ep, &cand_unrel, 2000).unwrap();
    let r_unrel = BehaviouralDriftEngine::analyze_fingerprints(&fp_bu, &fp_cu, &[], 2000);
    assert_eq!(
        r_unrel.verdict.classification,
        CompatibilityClass::HardBreaking
    );
}

#[test]
fn semantic_and_operational_edge_cases() {
    let ep = EndpointId("ep-audit".to_string());

    // Single extreme latency outlier in <5 samples with stable median -> Ambiguous (not HardBreaking).
    let base_lat: Vec<ApiObservation> = (0..6)
        .map(|_| {
            make_obs(
                Some(200),
                10,
                vec![
                    ("date", "Mon, 26 Dec 2026 00:00:00 GMT"),
                    ("x-request-id", "req-1"),
                ],
                Some(json!({"ok": true})),
            )
        })
        .collect();
    let outlier_cand = vec![
        make_obs(
            Some(200),
            10,
            vec![
                ("date", "Mon, 26 Dec 2026 00:01:00 GMT"),
                ("x-request-id", "req-999"),
            ],
            Some(json!({"ok": true})),
        ),
        make_obs(Some(200), 11, vec![], Some(json!({"ok": true}))),
        make_obs(Some(200), 300, vec![], Some(json!({"ok": true}))),
    ];

    let fp_bl = FingerprintBuilder::from_observations(&ep, &base_lat, 1000).unwrap();
    let fp_ol = FingerprintBuilder::from_observations(&ep, &outlier_cand, 2000).unwrap();
    let r_ol = BehaviouralDriftEngine::analyze_fingerprints(&fp_bl, &fp_ol, &[], 2000);
    assert_eq!(r_ol.verdict.classification, CompatibilityClass::Ambiguous);
    assert!(r_ol
        .explanations
        .iter()
        .any(|e| e.event.drift_kind == DriftKind::LatencyRegression));
    // Volatile headers (`date`, `x-request-id`) must NOT emit HeaderChanged.
    assert!(!r_ol
        .explanations
        .iter()
        .any(|e| e.event.drift_kind == DriftKind::HeaderChanged));
}

#[test]
fn compatibility_and_impact_boundaries() {
    assert_eq!(ImpactTier::from_score(0), ImpactTier::P3Low);
    assert_eq!(ImpactTier::from_score(24), ImpactTier::P3Low);
    assert_eq!(ImpactTier::from_score(25), ImpactTier::P2Medium);
    assert_eq!(ImpactTier::from_score(49), ImpactTier::P2Medium);
    assert_eq!(ImpactTier::from_score(50), ImpactTier::P1High);
    assert_eq!(ImpactTier::from_score(79), ImpactTier::P1High);
    assert_eq!(ImpactTier::from_score(80), ImpactTier::P0Critical);
    assert_eq!(ImpactTier::from_score(100), ImpactTier::P0Critical);

    // Low-confidence HardBreaking must NOT be downgraded by confidence.
    let ep = EndpointId("ep-bound".to_string());
    let base = vec![make_obs(
        Some(200),
        10,
        vec![],
        Some(json!({"id": 1, "secret_code": "X"})),
    )];
    let cand = vec![make_obs(Some(200), 200, vec![], Some(json!({"id": 1})))];
    let fp_b = FingerprintBuilder::from_observations(&ep, &base, 1000).unwrap();
    let fp_c = FingerprintBuilder::from_observations(&ep, &cand, 2000).unwrap();
    let edges = vec![DependencyGraphEdge {
        edge_id: "e1".to_string(),
        consumer_id: "checkout".to_string(),
        endpoint_id: ep.clone(),
        json_pointer: "/secret_code".to_string(),
        access_mode: AccessMode::ReadRequired,
        source_evidence: EvidenceSource::ContractManifest,
        last_seen_ms: 1000,
    }];
    let r = BehaviouralDriftEngine::analyze_fingerprints(&fp_b, &fp_c, &edges, 2000);
    assert_eq!(r.verdict.classification, CompatibilityClass::HardBreaking);
    assert_eq!(
        r.verdict.recommended_action,
        RecommendedAction::BlockRelease
    );
    assert_eq!(r.verdict.affected_consumers, vec!["checkout".to_string()]);
    assert!(r.verdict.impact_score >= 80);

    // Empty explanations -> NonBreaking, score 0, None.
    let empty_v = assess_compatibility(&ep, &[], &edges, 1000);
    assert_eq!(empty_v.impact_score, 0);
    assert_eq!(empty_v.recommended_action, RecommendedAction::None);
}

#[test]
fn generalization_40_case_holdout_metrics() {
    let ep = EndpointId("ep-holdout".to_string());
    let mut cases: Vec<(&str, bool, Vec<ApiObservation>, Vec<ApiObservation>)> = Vec::new();

    // --- 10 Unseen Structural Changes (expected breaking/ambiguous = true) ---
    for i in 0..5 {
        // 5 field renames with distinct realistic names
        let old_k = [
            "customer_email",
            "shipping_address",
            "invoice_number",
            "tax_amount",
            "postal_code",
        ][i];
        let new_k = [
            "customerEmail",
            "shippingAddress",
            "invoiceNumber",
            "taxAmount",
            "postalCode",
        ][i];
        cases.push((
            "struct_rename",
            true,
            vec![make_obs(Some(200), 10, vec![], Some(json!({old_k: "val"})))],
            vec![make_obs(Some(200), 10, vec![], Some(json!({new_k: "val"})))],
        ));
    }
    for i in 0..5 {
        // 5 required field removals
        let rem_k = [
            "account_status",
            "ledger_id",
            "currency_code",
            "tenant_id",
            "created_by",
        ][i];
        cases.push((
            "struct_remove",
            true,
            vec![make_obs(
                Some(200),
                10,
                vec![],
                Some(json!({"ok": true, rem_k: "abc"})),
            )],
            vec![make_obs(Some(200), 10, vec![], Some(json!({"ok": true})))],
        ));
    }

    // --- 10 Unseen Semantic / Distribution Changes (expected breaking/ambiguous = true) ---
    for i in 0..4 {
        // 4 type changes (int -> string / bool -> int)
        let k = ["qty", "limit", "retry_count", "version"][i];
        cases.push((
            "sem_type",
            true,
            vec![make_obs(Some(200), 10, vec![], Some(json!({k: 10})))],
            vec![make_obs(Some(200), 10, vec![], Some(json!({k: "10"})))],
        ));
    }
    for i in 0..3 {
        // 3 scale shifts (100x)
        let k = ["subtotal", "discount", "fee"][i];
        cases.push((
            "sem_scale",
            true,
            vec![make_obs(Some(200), 10, vec![], Some(json!({k: 5000.0})))],
            vec![make_obs(Some(200), 10, vec![], Some(json!({k: 50.0})))],
        ));
    }
    for i in 0..3 {
        // 3 default/constant shifts
        let (k, v1, v2) = [
            ("region", "us-east", "eu-west"),
            ("unit", "kg", "lb"),
            ("env", "prod", "staging"),
        ][i];
        cases.push((
            "sem_default",
            true,
            vec![
                make_obs(Some(200), 10, vec![], Some(json!({k: v1}))),
                make_obs(Some(200), 10, vec![], Some(json!({k: v1}))),
            ],
            vec![
                make_obs(Some(200), 10, vec![], Some(json!({k: v2}))),
                make_obs(Some(200), 10, vec![], Some(json!({k: v2}))),
            ],
        ));
    }

    // --- 10 Unseen Operational Changes (expected breaking/ambiguous = true) ---
    for status in [401u16, 403, 429, 500, 502, 503] {
        cases.push((
            "op_status",
            true,
            vec![make_obs(Some(200), 10, vec![], Some(json!({"ok": true})))],
            vec![make_obs(
                Some(status),
                10,
                vec![],
                Some(json!({"error": "fail"})),
            )],
        ));
    }
    for i in 0..2 {
        // 2 sustained latency regressions (5 samples)
        let base: Vec<ApiObservation> = (0..5)
            .map(|_| make_obs(Some(200), 12 + i, vec![], Some(json!({"ok": true}))))
            .collect();
        let cand: Vec<ApiObservation> = (0..5)
            .map(|_| make_obs(Some(200), 180 + i * 20, vec![], Some(json!({"ok": true}))))
            .collect();
        cases.push(("op_latency", true, base, cand));
    }
    for hdr in ["x-tenant-id", "x-signature"] {
        // 2 required header removals
        let base: Vec<ApiObservation> = (0..5)
            .map(|_| make_obs(Some(200), 10, vec![(hdr, "v1")], Some(json!({"ok": true}))))
            .collect();
        let cand: Vec<ApiObservation> = (0..5)
            .map(|_| make_obs(Some(200), 10, vec![], Some(json!({"ok": true}))))
            .collect();
        cases.push(("op_header", true, base, cand));
    }

    // --- 10 Benign Variations (expected breaking/ambiguous = false) ---
    for i in 0..4 {
        // Ephemeral UUID / timestamp variation (6 samples)
        let base: Vec<ApiObservation> = (0..6)
            .map(|j| make_obs(Some(200), 10, vec![], Some(json!({"trace_id": format!("550e8400-e29b-41d4-a716-446655440{i}{j:02}"), "ok": true}))))
            .collect();
        let cand: Vec<ApiObservation> = (0..6)
            .map(|j| make_obs(Some(200), 11, vec![], Some(json!({"trace_id": format!("9b1deb4d-3b7d-4bad-9bdd-2b0d7b3dc{i}{j:02}"), "ok": true}))))
            .collect();
        cases.push(("benign_ephemeral", false, base, cand));
    }
    for i in 0..3 {
        // Additive optional metadata fields
        let meta_k = ["_debug", "_region", "_trace"][i];
        cases.push((
            "benign_additive",
            false,
            vec![make_obs(Some(200), 10, vec![], Some(json!({"id": 1})))],
            vec![make_obs(
                Some(200),
                10,
                vec![],
                Some(json!({"id": 1, meta_k: "v"})),
            )],
        ));
    }
    for i in 0..3 {
        // Volatile header changes + minor noisy latency within normal envelope
        let base: Vec<ApiObservation> = (0..5)
            .map(|j| {
                make_obs(
                    Some(200),
                    15 + j * 2,
                    vec![("date", "Mon"), ("etag", "a")],
                    Some(json!({"id": i})),
                )
            })
            .collect();
        let cand: Vec<ApiObservation> = (0..5)
            .map(|j| {
                make_obs(
                    Some(200),
                    16 + j * 2,
                    vec![("date", "Tue"), ("etag", "b")],
                    Some(json!({"id": i})),
                )
            })
            .collect();
        cases.push(("benign_volatile_hdr", false, base, cand));
    }

    assert_eq!(cases.len(), 40);

    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut fn_ = 0usize;
    let mut tn = 0usize;

    for (label, expected_breaking, base_obs, cand_obs) in cases {
        let fp_b = FingerprintBuilder::from_observations(&ep, &base_obs, 1000).unwrap();
        let fp_c = FingerprintBuilder::from_observations(&ep, &cand_obs, 2000).unwrap();
        let report = BehaviouralDriftEngine::analyze_fingerprints(&fp_b, &fp_c, &[], 2000);
        let predicted_breaking = report.verdict.classification != CompatibilityClass::NonBreaking;

        match (expected_breaking, predicted_breaking) {
            (true, true) => tp += 1,
            (false, true) => {
                fp += 1;
                eprintln!("FALSE POSITIVE in {label}: {:?}", report.summary);
            }
            (true, false) => {
                fn_ += 1;
                eprintln!("FALSE NEGATIVE in {label}: {:?}", report.summary);
            }
            (false, false) => tn += 1,
        }
    }

    let precision = tp as f64 / (tp + fp).max(1) as f64;
    let recall = tp as f64 / (tp + fn_).max(1) as f64;
    let f1 = 2.0 * precision * recall / (precision + recall).max(1e-9);
    eprintln!(
        "HOLDOUT_METRICS: N=40 TP={tp} FP={fp} FN={fn_} TN={tn} Precision={precision:.4} Recall={recall:.4} F1={f1:.4}"
    );

    assert!(precision >= 0.90, "precision {precision} < 0.90");
    assert!(recall >= 0.90, "recall {recall} < 0.90");
}
