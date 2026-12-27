//! Operational drift detection: HTTP status shifts, 4xx/5xx/429 error spikes,
//! header/auth/content-type changes, and MAD/p95 latency breaches.

use std::collections::BTreeSet;

use serde_json::json;

use arx_core::{
    BehaviourFingerprint, CompatibilityClass, DriftDimension, DriftEvent, DriftExplanation,
    DriftKind, SnapshotId,
};

/// Detect operational drift between `baseline` and `candidate` fingerprints.
pub fn detect_operational_drift(
    baseline: &BehaviourFingerprint,
    candidate: &BehaviourFingerprint,
    now_ms: i64,
) -> Vec<DriftExplanation> {
    let mut out = Vec::new();
    let base_snap = SnapshotId(baseline.fingerprint_id.clone());
    let cand_snap = SnapshotId(candidate.fingerprint_id.clone());

    // 1. Status code changes (new error codes or success-code shift).
    let base_statuses: BTreeSet<u16> = baseline.status_distribution.keys().copied().collect();
    let cand_statuses: BTreeSet<u16> = candidate.status_distribution.keys().copied().collect();

    for (idx, &new_status) in cand_statuses.difference(&base_statuses).enumerate() {
        let (kind, class, conf, rationale) = match new_status {
            401 | 403 => (
                DriftKind::AuthSchemeChanged,
                CompatibilityClass::HardBreaking,
                0.99,
                format!("New authentication/authorization failure HTTP {new_status} observed"),
            ),
            429 | 500..=599 => (
                DriftKind::StatusCodeChanged,
                CompatibilityClass::HardBreaking,
                0.97,
                format!("New upstream error/rate-limit status HTTP {new_status} introduced"),
            ),
            200..=299 => (
                DriftKind::StatusCodeChanged,
                CompatibilityClass::SoftBreaking,
                0.91,
                format!("Success status code shifted to HTTP {new_status}"),
            ),
            _ => (
                DriftKind::StatusCodeChanged,
                CompatibilityClass::HardBreaking,
                0.94,
                format!("New HTTP status code {new_status} observed"),
            ),
        };

        let ev = DriftEvent {
            event_id: format!("drf-stat-{now_ms}-{idx}"),
            endpoint_id: baseline.endpoint_id.clone(),
            baseline_snapshot_id: base_snap.clone(),
            current_snapshot_id: cand_snap.clone(),
            drift_kind: kind,
            json_pointer: "/".to_string(),
            old_value: Some(json!(base_statuses)),
            new_value: Some(json!(cand_statuses)),
            detected_at_ms: now_ms,
        };
        out.push(DriftExplanation {
            event: ev,
            dimension: DriftDimension::Operational,
            classification: class,
            confidence: conf,
            rationale,
        });
    }

    // 2. Content-Type changes.
    if baseline.content_type != candidate.content_type {
        let ev = DriftEvent {
            event_id: format!("drf-ct-{now_ms}"),
            endpoint_id: baseline.endpoint_id.clone(),
            baseline_snapshot_id: base_snap.clone(),
            current_snapshot_id: cand_snap.clone(),
            drift_kind: DriftKind::ContentTypeChanged,
            json_pointer: "/".to_string(),
            old_value: Some(json!(baseline.content_type)),
            new_value: Some(json!(candidate.content_type)),
            detected_at_ms: now_ms,
        };
        out.push(DriftExplanation {
            event: ev,
            dimension: DriftDimension::Operational,
            classification: CompatibilityClass::HardBreaking,
            confidence: 0.95,
            rationale: format!(
                "Response Content-Type changed from {:?} to {:?}",
                baseline.content_type, candidate.content_type
            ),
        });
    }

    // 3. Required header changes (excluding volatile headers).
    let base_hdrs: BTreeSet<&String> = baseline.required_headers.iter().collect();
    let cand_hdrs: BTreeSet<&String> = candidate.required_headers.iter().collect();
    let volatile: BTreeSet<&String> = baseline
        .volatile_headers
        .iter()
        .chain(candidate.volatile_headers.iter())
        .collect();

    for (idx, h) in base_hdrs.difference(&cand_hdrs).enumerate() {
        if volatile.contains(h) {
            continue;
        }
        let ev = DriftEvent {
            event_id: format!("drf-hrem-{now_ms}-{idx}"),
            endpoint_id: baseline.endpoint_id.clone(),
            baseline_snapshot_id: base_snap.clone(),
            current_snapshot_id: cand_snap.clone(),
            drift_kind: DriftKind::HeaderChanged,
            json_pointer: format!("/headers/{h}"),
            old_value: Some(json!({"required": true})),
            new_value: Some(json!({"required": false})),
            detected_at_ms: now_ms,
        };
        out.push(DriftExplanation {
            event: ev,
            dimension: DriftDimension::Operational,
            classification: CompatibilityClass::SoftBreaking,
            confidence: 0.88,
            rationale: format!("Previously consistent response header '{h}' is no longer present"),
        });
    }

    // 4. Latency envelope breach (p95 > 2x & +50ms, OR median shift > 4 sigma_MAD).
    // Guard against single-sample/small-sample outlier false positives:
    // if only p95 spiked while p50 stayed within 2*sigma_MAD on < 5 samples, mark Ambiguous.
    let p95_ratio = candidate.latency_p95_ms as f64 / (baseline.latency_p95_ms.max(1) as f64);
    let p95_delta = candidate.latency_p95_ms as f64 - baseline.latency_p95_ms as f64;
    let sigma_mad = (1.4826 * baseline.latency_mad_ms).max(5.0);
    let p50_delta = candidate.latency_p50_ms as f64 - baseline.latency_p50_ms as f64;
    let p50_breach = (p50_delta / sigma_mad) > 4.0;
    let p95_breach = p95_ratio > 2.0 && p95_delta > 50.0;

    if p95_breach || p50_breach {
        let (class, conf) = if !p50_breach && candidate.sample_count < 5 {
            (CompatibilityClass::Ambiguous, 0.60)
        } else {
            (CompatibilityClass::HardBreaking, 0.88)
        };
        let ev = DriftEvent {
            event_id: format!("drf-lat-{now_ms}"),
            endpoint_id: baseline.endpoint_id.clone(),
            baseline_snapshot_id: base_snap,
            current_snapshot_id: cand_snap,
            drift_kind: DriftKind::LatencyRegression,
            json_pointer: "/".to_string(),
            old_value: Some(json!({
                "p50_ms": baseline.latency_p50_ms,
                "p95_ms": baseline.latency_p95_ms
            })),
            new_value: Some(json!({
                "p50_ms": candidate.latency_p50_ms,
                "p95_ms": candidate.latency_p95_ms
            })),
            detected_at_ms: now_ms,
        };
        out.push(DriftExplanation {
            event: ev,
            dimension: DriftDimension::Operational,
            classification: class,
            confidence: conf,
            rationale: format!(
                "Latency regression detected: p50 {}ms -> {}ms, p95 {}ms -> {}ms (samples={})",
                baseline.latency_p50_ms,
                candidate.latency_p50_ms,
                baseline.latency_p95_ms,
                candidate.latency_p95_ms,
                candidate.sample_count
            ),
        });
    }

    out
}
