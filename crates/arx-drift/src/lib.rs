//! Multi-dimensional drift detection, behaviour fingerprinting, semantic
//! compatibility assessment, and explainable drift reports for APIResilience-X.

pub mod compatibility;
pub mod fingerprint;
pub mod impact;
pub mod operational;
pub mod report;
pub mod semantic;
pub mod structural;

pub use compatibility::assess_compatibility;
pub use fingerprint::FingerprintBuilder;
pub use impact::ImpactAnalysisEngine;
pub use report::BehaviouralDriftEngine;

use arx_core::{
    parse_json_bounded, ArxError, ArxResult, CompatibilityClass, CompatibilityVerdict,
    DependencyGraphEdge, DriftEvent, ImpactTier, SchemaSnapshot,
};

/// Boundary trait for drift & compatibility analysis.
pub trait DriftAnalyzer: Send + Sync {
    /// Compare a candidate snapshot against a baseline snapshot.
    fn detect_drift(
        &self,
        baseline: &SchemaSnapshot,
        candidate: &SchemaSnapshot,
    ) -> ArxResult<Vec<DriftEvent>>;

    /// Assess semantic compatibility and blast-radius impact.
    fn assess_verdict(
        &self,
        events: &[DriftEvent],
        edges: &[DependencyGraphEdge],
    ) -> ArxResult<CompatibilityVerdict>;
}

/// Parse raw JSON bytes with bounded depth and validate against a JSON Schema.
pub fn validate_json_bytes_against_schema(
    schema: &serde_json::Value,
    raw_bytes: &[u8],
    max_depth: usize,
) -> ArxResult<serde_json::Value> {
    let instance = parse_json_bounded(raw_bytes, max_depth)?;
    validate_json_against_schema(schema, &instance)?;
    Ok(instance)
}

/// Validate a JSON instance against a Draft 2020-12 JSON Schema.
pub fn validate_json_against_schema(
    schema: &serde_json::Value,
    instance: &serde_json::Value,
) -> ArxResult<()> {
    let validator = jsonschema::JSONSchema::compile(schema)
        .map_err(|e| ArxError::Validation(format!("invalid JSON schema: {e}")))?;

    if validator.is_valid(instance) {
        Ok(())
    } else {
        let msgs: Vec<String> = validator
            .validate(instance)
            .err()
            .into_iter()
            .flatten()
            .take(5)
            .map(|e| e.to_string())
            .collect();
        Err(ArxError::Validation(format!(
            "schema validation failed: {}",
            msgs.join("; ")
        )))
    }
}

/// Map a [`CompatibilityClass`] and raw score to an [`ImpactTier`].
pub fn classify_impact(class: CompatibilityClass, score: u8) -> ImpactTier {
    match class {
        CompatibilityClass::NonBreaking => ImpactTier::from_score(score.min(24)),
        _ => ImpactTier::from_score(score),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arx_core::{ApiObservation, EndpointId, HttpMethod, ObservationOutcome};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn obs(status: u16, latency_ms: u64, body: serde_json::Value) -> ApiObservation {
        ApiObservation {
            schema_version: 1,
            observation_id: "obs-1".to_string(),
            endpoint_id: EndpointId("ep-unseen".to_string()),
            service_name: "unseen-svc".to_string(),
            method: HttpMethod::Get,
            request_url_redacted: "https://api.example.com/v1/items".to_string(),
            request_profile: BTreeMap::new(),
            status_code: Some(status),
            content_type: Some("application/json".to_string()),
            sanitized_headers: BTreeMap::new(),
            body_json: Some(body),
            body_truncated: false,
            latency_ms,
            observed_at_ms: 1000,
            outcome: ObservationOutcome::Success,
            error_class: None,
            error_message: None,
        }
    }

    #[test]
    fn schema_validation_accepts_valid_and_rejects_invalid_json() {
        let schema = json!({
            "type": "object",
            "required": ["order_id", "user_id"],
            "properties": {
                "order_id": {"type": "string"},
                "user_id": {"type": "string"}
            }
        });
        let valid = json!({"order_id": "o1", "user_id": "u1"});
        let invalid = json!({"order_id": "o1"});

        assert!(validate_json_against_schema(&schema, &valid).is_ok());
        assert!(matches!(
            validate_json_against_schema(&schema, &invalid),
            Err(ArxError::Validation(_))
        ));
    }

    #[test]
    fn detects_unseen_nested_rename_and_filters_ephemeral_noise() {
        let base_samples: Vec<ApiObservation> = (0..6)
            .map(|i| {
                obs(
                    200,
                    12,
                    json!({
                        "request_id": format!("550e8400-e29b-41d4-a716-44665544000{i}"),
                        "account": {"customer_name": "Ada", "tier": "pro"}
                    }),
                )
            })
            .collect();
        let cand_samples: Vec<ApiObservation> = (0..6)
            .map(|i| {
                obs(
                    200,
                    14,
                    json!({
                        "request_id": format!("9b1deb4d-3b7d-4bad-9bdd-2b0d7b3dcb6{i}"),
                        "account": {"customerName": "Ada", "tier": "pro"}
                    }),
                )
            })
            .collect();

        let base_fp = FingerprintBuilder::from_observations(
            &EndpointId("ep-unseen".into()),
            &base_samples,
            1000,
        )
        .unwrap();
        let cand_fp = FingerprintBuilder::from_observations(
            &EndpointId("ep-unseen".into()),
            &cand_samples,
            2000,
        )
        .unwrap();

        let report = BehaviouralDriftEngine::analyze_fingerprints(&base_fp, &cand_fp, &[], 3000);
        assert_eq!(
            report.verdict.classification,
            CompatibilityClass::SoftBreaking
        );
        assert_eq!(report.explanations.len(), 1);
        assert_eq!(
            report.explanations[0].event.drift_kind,
            arx_core::DriftKind::FieldRenamed
        );
        assert!(report.filtered_noise_count >= 1);
    }

    #[test]
    fn sparse_optional_field_absence_triggers_ambiguous_not_hard_breaking() {
        // Field `promo` present in 1 of 5 baseline samples (20%).
        // Absent in 1 candidate sample -> P_chance = 0.8^1 = 0.80 > 0.05 -> Ambiguous.
        let mut base_samples = vec![obs(200, 10, json!({"id": 1, "promo": "SAVE10"}))];
        for _ in 0..4 {
            base_samples.push(obs(200, 10, json!({"id": 1})));
        }
        let cand_samples = vec![obs(200, 10, json!({"id": 1}))];

        let base_fp = FingerprintBuilder::from_observations(
            &EndpointId("ep-unseen".into()),
            &base_samples,
            1000,
        )
        .unwrap();
        let cand_fp = FingerprintBuilder::from_observations(
            &EndpointId("ep-unseen".into()),
            &cand_samples,
            2000,
        )
        .unwrap();

        let report = BehaviouralDriftEngine::analyze_fingerprints(&base_fp, &cand_fp, &[], 3000);
        assert_eq!(report.verdict.classification, CompatibilityClass::Ambiguous);
        assert_eq!(
            report.explanations[0].event.drift_kind,
            arx_core::DriftKind::FieldAmbiguousAbsence
        );
    }
}
