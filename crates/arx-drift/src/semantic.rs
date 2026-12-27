//! Semantic drift detection: type changes, format changes, enum mutations,
//! numeric scale shifts (e.g. cents -> dollars), default shifts, and pagination changes.

use std::collections::BTreeSet;

use serde_json::json;

use arx_core::{
    BehaviourFingerprint, CompatibilityClass, DriftDimension, DriftEvent, DriftExplanation,
    DriftKind, FormatTag, SnapshotId,
};

use crate::fingerprint::{TYPE_FLOAT, TYPE_INT, TYPE_NULL, TYPE_STRING};
use crate::structural::primary_shape;

/// Detect semantic drift across matching fields and endpoint patterns.
pub fn detect_semantic_drift(
    baseline: &BehaviourFingerprint,
    candidate: &BehaviourFingerprint,
    now_ms: i64,
) -> Vec<DriftExplanation> {
    let mut out = Vec::new();
    let base_snap = SnapshotId(baseline.fingerprint_id.clone());
    let cand_snap = SnapshotId(candidate.fingerprint_id.clone());

    if baseline.pagination_style != candidate.pagination_style {
        let ev = DriftEvent {
            event_id: format!("drf-pag-{now_ms}"),
            endpoint_id: baseline.endpoint_id.clone(),
            baseline_snapshot_id: base_snap.clone(),
            current_snapshot_id: cand_snap.clone(),
            drift_kind: DriftKind::PaginationChanged,
            json_pointer: "/".to_string(),
            old_value: Some(json!(baseline.pagination_style)),
            new_value: Some(json!(candidate.pagination_style)),
            detected_at_ms: now_ms,
        };
        out.push(DriftExplanation {
            event: ev,
            dimension: DriftDimension::Semantic,
            classification: CompatibilityClass::SoftBreaking,
            confidence: 0.93,
            rationale: format!(
                "Pagination style changed from {:?} to {:?}",
                baseline.pagination_style, candidate.pagination_style
            ),
        });
    }

    let Some((_, base_shape)) = primary_shape(baseline) else {
        return out;
    };
    let Some((_, cand_shape)) = primary_shape(candidate) else {
        return out;
    };

    for (idx, (path, base_p)) in base_shape.iter().enumerate() {
        let Some(cand_p) = cand_shape.get(path) else {
            continue;
        };

        // 1. Type changes (excluding nullability bit).
        let base_t = base_p.type_mask & !TYPE_NULL;
        let cand_t = cand_p.type_mask & !TYPE_NULL;
        if base_t != 0 && cand_t != 0 && base_t != cand_t {
            let is_safe_widening = base_t == TYPE_INT && cand_t == TYPE_FLOAT;
            let is_soft_string = base_t == TYPE_INT && cand_t == TYPE_STRING;
            let (class, conf, detail) = if is_safe_widening {
                (
                    CompatibilityClass::SoftBreaking,
                    0.92,
                    "Numeric type widened from Int to Float",
                )
            } else if is_soft_string {
                (
                    CompatibilityClass::HardBreaking,
                    0.95,
                    "Field type changed from Int to String",
                )
            } else {
                (
                    CompatibilityClass::HardBreaking,
                    0.97,
                    "Incompatible field type change",
                )
            };

            let ev = DriftEvent {
                event_id: format!("drf-type-{now_ms}-{idx}"),
                endpoint_id: baseline.endpoint_id.clone(),
                baseline_snapshot_id: base_snap.clone(),
                current_snapshot_id: cand_snap.clone(),
                drift_kind: DriftKind::TypeChanged,
                json_pointer: path.clone(),
                old_value: Some(json!({"type_mask": base_t})),
                new_value: Some(json!({"type_mask": cand_t})),
                detected_at_ms: now_ms,
            };
            out.push(DriftExplanation {
                event: ev,
                dimension: DriftDimension::Semantic,
                classification: class,
                confidence: conf,
                rationale: format!("{detail} at '{path}' (mask {base_t} -> {cand_t})"),
            });
            continue;
        }

        // 2. Format changes (e.g. UUID -> FreeText or Iso8601Timestamp -> NumericString).
        if base_p.format_tag != cand_p.format_tag
            && base_p.format_tag != FormatTag::None
            && cand_p.format_tag != FormatTag::None
        {
            let ev = DriftEvent {
                event_id: format!("drf-fmt-{now_ms}-{idx}"),
                endpoint_id: baseline.endpoint_id.clone(),
                baseline_snapshot_id: base_snap.clone(),
                current_snapshot_id: cand_snap.clone(),
                drift_kind: DriftKind::FormatChanged,
                json_pointer: path.clone(),
                old_value: Some(json!(base_p.format_tag)),
                new_value: Some(json!(cand_p.format_tag)),
                detected_at_ms: now_ms,
            };
            out.push(DriftExplanation {
                event: ev,
                dimension: DriftDimension::Semantic,
                classification: CompatibilityClass::HardBreaking,
                confidence: 0.90,
                rationale: format!(
                    "String format at '{path}' changed from {:?} to {:?}",
                    base_p.format_tag, cand_p.format_tag
                ),
            });
        }

        if base_p.is_ephemeral_id || cand_p.is_ephemeral_id {
            continue;
        }

        // 3. Numeric scale / sign shifts (e.g. cents 2500 -> dollars 25.0).
        if let (Some(br), Some(cr)) = (base_p.numeric_range, cand_p.numeric_range) {
            let b_mid = (br.min + br.max) / 2.0;
            let c_mid = (cr.min + cr.max) / 2.0;
            let sign_flip = (br.min >= 0.0 && cr.min < 0.0) || (br.max < 0.0 && cr.max >= 0.0);
            let scale_shift = b_mid.abs() >= 1.0
                && c_mid.abs() >= 1.0
                && (b_mid.abs() / c_mid.abs() >= 10.0 || c_mid.abs() / b_mid.abs() >= 10.0);

            if sign_flip || scale_shift {
                let ev = DriftEvent {
                    event_id: format!("drf-scale-{now_ms}-{idx}"),
                    endpoint_id: baseline.endpoint_id.clone(),
                    baseline_snapshot_id: base_snap.clone(),
                    current_snapshot_id: cand_snap.clone(),
                    drift_kind: DriftKind::NumericScaleShifted,
                    json_pointer: path.clone(),
                    old_value: Some(json!(br)),
                    new_value: Some(json!(cr)),
                    detected_at_ms: now_ms,
                };
                out.push(DriftExplanation {
                    event: ev,
                    dimension: DriftDimension::Semantic,
                    classification: CompatibilityClass::HardBreaking,
                    confidence: 0.92,
                    rationale: format!(
                        "Numeric range at '{path}' shifted significantly ([{}, {}] -> [{}, {}])",
                        br.min, br.max, cr.min, cr.max
                    ),
                });
            }
        }

        // 4. Enum / constant default value shifts.
        if let (Some(be), Some(ce)) = (&base_p.enum_values, &cand_p.enum_values) {
            if be != ce {
                if be.len() == 1 && ce.len() == 1 {
                    let old_v = be.iter().next().cloned().unwrap_or_default();
                    let new_v = ce.iter().next().cloned().unwrap_or_default();
                    let ev = DriftEvent {
                        event_id: format!("drf-def-{now_ms}-{idx}"),
                        endpoint_id: baseline.endpoint_id.clone(),
                        baseline_snapshot_id: base_snap.clone(),
                        current_snapshot_id: cand_snap.clone(),
                        drift_kind: DriftKind::DefaultValueChanged,
                        json_pointer: path.clone(),
                        old_value: Some(json!(old_v)),
                        new_value: Some(json!(new_v)),
                        detected_at_ms: now_ms,
                    };
                    out.push(DriftExplanation {
                        event: ev,
                        dimension: DriftDimension::Semantic,
                        classification: CompatibilityClass::Ambiguous,
                        confidence: 0.85,
                        rationale: format!(
                            "Default/constant value at '{path}' changed from '{old_v}' to '{new_v}'"
                        ),
                    });
                } else {
                    let removed_vals: BTreeSet<&String> = be.difference(ce).collect();
                    let added_vals: BTreeSet<&String> = ce.difference(be).collect();
                    let class = if !removed_vals.is_empty() {
                        CompatibilityClass::HardBreaking
                    } else {
                        CompatibilityClass::Ambiguous
                    };
                    let ev = DriftEvent {
                        event_id: format!("drf-enum-{now_ms}-{idx}"),
                        endpoint_id: baseline.endpoint_id.clone(),
                        baseline_snapshot_id: base_snap.clone(),
                        current_snapshot_id: cand_snap.clone(),
                        drift_kind: DriftKind::EnumChanged,
                        json_pointer: path.clone(),
                        old_value: Some(json!(be)),
                        new_value: Some(json!(ce)),
                        detected_at_ms: now_ms,
                    };
                    out.push(DriftExplanation {
                        event: ev,
                        dimension: DriftDimension::Semantic,
                        classification: class,
                        confidence: 0.90,
                        rationale: format!(
                            "Enum values at '{path}' changed (added={:?}, removed={:?})",
                            added_vals, removed_vals
                        ),
                    });
                }
            }
        }
    }

    out
}
