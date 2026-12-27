//! Deterministic safe adapter synthesis from drift evidence (`Phase 4B & 4C`).

use arx_core::{
    AdapterId, AdapterLifecycleState, AdapterProposal, AdapterSafetyClass, AdapterSpec, ArxError,
    ArxResult, BehaviourFingerprint, CompatibilityClass, DriftKind, ExplainableDriftReport,
    JsonPrimitive, SandboxLimits, SnapshotId, TransformOp, ValidationStatus,
};

use crate::validator::{compute_ops_sha256, validate_adapter_spec};

/// Deterministic synthesizer producing pure-data [`AdapterProposal`]s.
pub struct AdapterSynthesizer;

impl AdapterSynthesizer {
    /// Synthesize a safe, pure-data [`AdapterProposal`] from an [`ExplainableDriftReport`].
    ///
    /// Enforces all Phase 4C safety gates: high confidence never bypasses a
    /// safety gate, and unsafe/lossy/auth/scale/outage drifts are rejected.
    pub fn synthesize(
        report: &ExplainableDriftReport,
        baseline_fp: &BehaviourFingerprint,
        version: u32,
        now_ms: i64,
    ) -> ArxResult<AdapterProposal> {
        if report.explanations.is_empty()
            || report.verdict.classification == CompatibilityClass::NonBreaking
        {
            return Err(ArxError::AdapterRejected(
                "no breaking drift requiring an adapter".to_string(),
            ));
        }

        // Safety Gate 1: Reject HardBreaking changes outright (auth, scale, 429/5xx, required removal, incompatible types).
        if report.verdict.classification == CompatibilityClass::HardBreaking {
            return Err(ArxError::AdapterRejected(format!(
                "HARD_BREAKING drift rejected by safety gate: {}",
                report.verdict.breaking_reasons.join("; ")
            )));
        }

        let mut ops: Vec<TransformOp> = Vec::new();
        let mut drift_event_ids: Vec<String> = Vec::new();
        let mut requires_human = report.verdict.classification == CompatibilityClass::Ambiguous
            || report.verdict.confidence < 0.90;

        for exp in &report.explanations {
            if exp.classification == CompatibilityClass::NonBreaking {
                continue;
            }
            drift_event_ids.push(exp.event.event_id.clone());

            match exp.event.drift_kind {
                DriftKind::AuthSchemeChanged => {
                    return Err(ArxError::AdapterRejected(
                        "UNSAFE_AUTH_BOUNDARY: authentication changes cannot be adapted"
                            .to_string(),
                    ));
                }
                DriftKind::NumericScaleShifted => {
                    return Err(ArxError::AdapterRejected(
                        "UNSAFE_FINANCIAL_OR_SCALE_SHIFT: numeric scale changes rejected"
                            .to_string(),
                    ));
                }
                DriftKind::SchemaFieldRemoved | DriftKind::FieldAmbiguousAbsence => {
                    return Err(ArxError::AdapterRejected(format!(
                        "MISSING_FIELD_NO_SAFE_DEFAULT: cannot synthesize missing '{}'",
                        exp.event.json_pointer
                    )));
                }
                DriftKind::FieldRenamed => {
                    let old_path = exp.event.json_pointer.clone();
                    let new_path = exp
                        .event
                        .new_value
                        .as_ref()
                        .and_then(|v| v.get("path"))
                        .and_then(|v| v.as_str())
                        .ok_or_else(|| {
                            ArxError::AdapterRejected("missing rename target path".to_string())
                        })?;

                    if exp.classification == CompatibilityClass::Ambiguous {
                        requires_human = true;
                    }
                    // Candidate response contains `new_path`; consumer expects `old_path`.
                    ops.push(TransformOp::RenameField {
                        from_pointer: new_path.to_string(),
                        to_pointer: old_path,
                    });
                }
                DriftKind::EnvelopeChanged => {
                    let wrapped = exp
                        .event
                        .new_value
                        .as_ref()
                        .and_then(|v| v.get("wrapped"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true);
                    let wrapper_key = exp
                        .event
                        .new_value
                        .as_ref()
                        .and_then(|v| v.get("wrapper_key"))
                        .and_then(|v| v.as_str())
                        .ok_or_else(|| {
                            ArxError::AdapterRejected("missing envelope wrapper_key".to_string())
                        })?
                        .to_string();
                    if wrapped {
                        ops.push(TransformOp::UnwrapEnvelope { wrapper_key });
                    } else {
                        ops.push(TransformOp::WrapEnvelope { wrapper_key });
                    }
                }
                DriftKind::TypeChanged => {
                    let old_mask = exp
                        .event
                        .old_value
                        .as_ref()
                        .and_then(|v| v.get("type_mask"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    let new_mask = exp
                        .event
                        .new_value
                        .as_ref()
                        .and_then(|v| v.get("type_mask"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    // Only lossless Int (4) -> Float (8) (or Float -> Int is forbidden).
                    if old_mask == 8 && new_mask == 4 {
                        ops.push(TransformOp::CoerceChecked {
                            pointer: exp.event.json_pointer.clone(),
                            from_type: JsonPrimitive::Int,
                            to_type: JsonPrimitive::Float,
                        });
                    } else {
                        return Err(ArxError::AdapterRejected(format!(
                            "LOSSY_OR_INCOMPATIBLE_TYPE_CHANGE at '{}' (mask {} -> {})",
                            exp.event.json_pointer, old_mask, new_mask
                        )));
                    }
                }
                DriftKind::StatusCodeChanged => {
                    if exp.classification == CompatibilityClass::SoftBreaking {
                        requires_human = true;
                        ops.push(TransformOp::MapStatus { from: 201, to: 200 });
                    } else {
                        return Err(ArxError::AdapterRejected(
                            "MASKING_UPSTREAM_FAILURE: cannot adapt non-2xx status".to_string(),
                        ));
                    }
                }
                DriftKind::DefaultValueChanged => {
                    return Err(ArxError::AdapterRejected(format!(
                        "UNPROVEN_DEFAULT_OR_SEMANTIC_SHIFT at '{}': requires manual policy",
                        exp.event.json_pointer
                    )));
                }
                other => {
                    return Err(ArxError::AdapterRejected(format!(
                        "unsupported drift kind {:?} for autonomous adapter synthesis",
                        other
                    )));
                }
            }
        }

        if ops.is_empty() {
            return Err(ArxError::AdapterRejected(
                "no safe TransformOps could be synthesized".to_string(),
            ));
        }

        let artifact_sha256 = compute_ops_sha256(&ops)?;
        let adapter_id = AdapterId(format!(
            "adp-{}-v{}-{}",
            report.endpoint_id.0,
            version,
            &artifact_sha256[..8]
        ));

        let spec = AdapterSpec {
            adapter_id,
            endpoint_id: report.endpoint_id.clone(),
            from_snapshot_id: SnapshotId(report.baseline_fingerprint_id.clone()),
            to_snapshot_id: SnapshotId(report.candidate_fingerprint_id.clone()),
            transform_ops: ops,
            rollback_safe: true,
            validation_status: ValidationStatus::Pending,
            artifact_sha256,
            generated_at_ms: now_ms,
        };

        validate_adapter_spec(&spec, SandboxLimits::default())?;

        let safety_class = if requires_human {
            AdapterSafetyClass::Tier2HumanApprovalRequired
        } else {
            AdapterSafetyClass::Tier0LosslessResponse
        };

        Ok(AdapterProposal {
            spec,
            version,
            target_contract_hash: baseline_fp.fingerprint_id.clone(),
            drift_event_ids,
            confidence: report.verdict.confidence,
            safety_class,
            lifecycle_state: AdapterLifecycleState::Proposed,
            approval_actor: None,
            approval_note: None,
            decision_at_ms: None,
            previous_adapter_id: None,
        })
    }
}
