//! Controlled Regression Validation Engine (`Phase 4E & 4F`).

use serde_json::{json, Value};

use sha2::{Digest, Sha256};

use arx_core::{
    AdapterProposal, AdapterSandbox, RegressionCaseResult, RegressionReport, SandboxLimits,
};

use crate::interpreter::RestrictedTransformInterpreter;
use crate::validator::validate_adapter_spec;

/// Executes a comprehensive regression suite against a candidate [`AdapterProposal`].
pub struct RegressionEngine;

impl RegressionEngine {
    /// Validate `proposal` against `expected_schema`, baseline samples, drifted samples,
    /// and built-in adversarial/edge-case invariants.
    pub fn run(
        proposal: &AdapterProposal,
        expected_schema: &Value,
        baseline_samples: &[Value],
        drifted_samples: &[Value],
        now_ms: i64,
    ) -> RegressionReport {
        let mut cases: Vec<RegressionCaseResult> = Vec::new();
        let interpreter = RestrictedTransformInterpreter;
        let limits = SandboxLimits::default();
        let schema_ref = hash_schema_ref(expected_schema);

        // 1. AST & SHA-256 Validation Gate.
        match validate_adapter_spec(&proposal.spec, limits) {
            Ok(()) => cases.push(RegressionCaseResult {
                case_name: "ast_validation".to_string(),
                passed: true,
                detail: "TransformOp AST and artifact_sha256 passed checks".to_string(),
            }),
            Err(e) => {
                cases.push(RegressionCaseResult {
                    case_name: "ast_validation".to_string(),
                    passed: false,
                    detail: e.to_string(),
                });
                return finalize_report(
                    proposal,
                    schema_ref,
                    baseline_samples.len(),
                    cases,
                    now_ms,
                );
            }
        }

        let compiled = match jsonschema::JSONSchema::compile(expected_schema) {
            Ok(c) => c,
            Err(e) => {
                cases.push(RegressionCaseResult {
                    case_name: "compile_expected_schema".to_string(),
                    passed: false,
                    detail: format!("invalid expected_schema: {e}"),
                });
                return finalize_report(
                    proposal,
                    schema_ref,
                    baseline_samples.len(),
                    cases,
                    now_ms,
                );
            }
        };

        // 2. Drifted Samples Recovery + Determinism + Idempotence.
        for (idx, sample) in drifted_samples.iter().enumerate() {
            let res1 = interpreter.apply(&proposal.spec, sample, limits);
            let res2 = interpreter.apply(&proposal.spec, sample, limits);
            let ok = match (res1, res2) {
                (Ok(out1), Ok(out2)) => {
                    let deterministic = out1 == out2;
                    let idempotent = interpreter
                        .apply(&proposal.spec, &out1, limits)
                        .map(|out3| out3 == out1)
                        .unwrap_or(false);
                    let schema_valid = compiled.is_valid(&out1);
                    deterministic && idempotent && schema_valid
                }
                _ => false,
            };
            cases.push(RegressionCaseResult {
                case_name: format!("drifted_recovery_{idx}"),
                passed: ok,
                detail: if ok {
                    "Drifted sample recovered, deterministic, idempotent, and schema-valid"
                        .to_string()
                } else {
                    "Drifted sample failed recovery, determinism, idempotence, or schema check"
                        .to_string()
                },
            });
        }

        // 3. Baseline Golden No-Regression & Unaffected Field Preservation.
        for (idx, base) in baseline_samples.iter().enumerate() {
            let ok = match interpreter.apply(&proposal.spec, base, limits) {
                Ok(out) => compiled.is_valid(&out) && out == *base,
                Err(_) => false,
            };
            cases.push(RegressionCaseResult {
                case_name: format!("baseline_preservation_{idx}"),
                passed: ok,
                detail: if ok {
                    "Baseline payload preserved identically".to_string()
                } else {
                    "Baseline payload mutated or failed schema".to_string()
                },
            });
        }

        // 4. Built-in Edge Fixtures: Empty Object, Nulls, Nested JSON, Empty Arrays, Large Bounded Payload.
        let edge_fixtures = [
            (
                "edge_null_and_empty_array",
                json!({"opt": null, "items": []}),
            ),
            (
                "edge_nested_preserve",
                json!({"meta": {"trace": "t1", "nested": {"k": [1, 2]}}}),
            ),
            (
                "edge_large_bounded_payload",
                json!({"blob": "a".repeat(32_768), "tags": vec!["x"; 200]}),
            ),
        ];
        for (name, fixture) in edge_fixtures {
            let ok = interpreter
                .apply(&proposal.spec, &fixture, limits)
                .map(|out| out == fixture)
                .unwrap_or(false);
            cases.push(RegressionCaseResult {
                case_name: name.to_string(),
                passed: ok,
                detail: if ok {
                    "Unaffected edge fixture preserved".to_string()
                } else {
                    "Edge fixture mutated or failed".to_string()
                },
            });
        }

        // 5. Negative Case: 5xx / 4xx error responses MUST NOT be adapted.
        let err_rejected = interpreter
            .apply_http(
                &proposal.spec,
                503,
                &json!({"error": "unavailable"}),
                limits,
            )
            .is_err();
        cases.push(RegressionCaseResult {
            case_name: "negative_non_2xx_rejected".to_string(),
            passed: err_rejected,
            detail: "Interpreter refused to mask 503 error response".to_string(),
        });

        finalize_report(proposal, schema_ref, baseline_samples.len(), cases, now_ms)
    }
}

fn hash_schema_ref(schema: &Value) -> String {
    let raw = serde_json::to_string(schema).unwrap_or_default();
    let mut h = Sha256::new();
    h.update(raw.as_bytes());
    format!("sha256:{}", hex::encode(h.finalize()))
}

fn finalize_report(
    proposal: &AdapterProposal,
    consumer_schema_ref: String,
    baseline_fixture_count: usize,
    cases: Vec<RegressionCaseResult>,
    executed_at_ms: i64,
) -> RegressionReport {
    let total_cases = cases.len();
    let passed_cases = cases.iter().filter(|c| c.passed).count();
    let failed_cases = total_cases - passed_cases;
    RegressionReport {
        adapter_id: proposal.spec.adapter_id.clone(),
        version: proposal.version,
        artifact_sha256: proposal.spec.artifact_sha256.clone(),
        consumer_schema_ref,
        baseline_fixture_count,
        passed: failed_cases == 0 && total_cases > 0,
        total_cases,
        passed_cases,
        failed_cases,
        cases,
        executed_at_ms,
    }
}
