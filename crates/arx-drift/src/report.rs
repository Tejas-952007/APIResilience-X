//! Explainable Drift Report assembly combining Structural, Semantic, and
//! Operational drift dimensions.

use arx_core::{
    BehaviourFingerprint, CompatibilityClass, DependencyGraphEdge, DriftExplanation,
    ExplainableDriftReport,
};

use crate::compatibility::assess_compatibility;
use crate::operational::detect_operational_drift;
use crate::semantic::detect_semantic_drift;
use crate::structural::{detect_structural_drift, primary_shape};

/// Phase 3 Behavioural Intelligence Engine.
#[derive(Debug, Default)]
pub struct BehaviouralDriftEngine;

impl BehaviouralDriftEngine {
    /// Analyze two [`BehaviourFingerprint`]s and produce a deterministic [`ExplainableDriftReport`].
    pub fn analyze_fingerprints(
        baseline: &BehaviourFingerprint,
        candidate: &BehaviourFingerprint,
        edges: &[DependencyGraphEdge],
        now_ms: i64,
    ) -> ExplainableDriftReport {
        let structural = detect_structural_drift(baseline, candidate, now_ms);
        let semantic = detect_semantic_drift(baseline, candidate, now_ms);
        let operational = detect_operational_drift(baseline, candidate, now_ms);

        let mut explanations: Vec<DriftExplanation> =
            Vec::with_capacity(structural.explanations.len() + semantic.len() + operational.len());
        explanations.extend(structural.explanations);
        explanations.extend(semantic);
        explanations.extend(operational);

        let filtered_noise_count = count_filtered_noise(baseline, candidate);
        let verdict = assess_compatibility(&baseline.endpoint_id, &explanations, edges, now_ms);

        let summary = if explanations.is_empty() {
            format!(
                "No breaking or behavioural drift detected for '{}' ({} ephemeral/volatile noise fields filtered).",
                baseline.endpoint_id.0, filtered_noise_count
            )
        } else {
            let breaking_count = explanations
                .iter()
                .filter(|e| e.classification != CompatibilityClass::NonBreaking)
                .count();
            format!(
                "Endpoint '{}' classified as {:?} (confidence={:.2}, impact={}/100 {:?}, action={:?}): {} total finding(s), {} breaking/ambiguous, {} noise field(s) filtered.",
                baseline.endpoint_id.0,
                verdict.classification,
                verdict.confidence,
                verdict.impact_score,
                verdict.impact_tier,
                verdict.recommended_action,
                explanations.len(),
                breaking_count,
                filtered_noise_count
            )
        };

        ExplainableDriftReport {
            report_id: format!("rpt-{}-{now_ms}", baseline.endpoint_id.0),
            endpoint_id: baseline.endpoint_id.clone(),
            baseline_fingerprint_id: baseline.fingerprint_id.clone(),
            candidate_fingerprint_id: candidate.fingerprint_id.clone(),
            generated_at_ms: now_ms,
            verdict,
            explanations,
            filtered_noise_count,
            summary,
        }
    }
}

fn count_filtered_noise(
    baseline: &BehaviourFingerprint,
    candidate: &BehaviourFingerprint,
) -> usize {
    let ephemeral_count = primary_shape(baseline)
        .map(|(_, s)| s.values().filter(|p| p.is_ephemeral_id).count())
        .unwrap_or(0);
    let volatile_count = baseline
        .volatile_headers
        .iter()
        .filter(|h| candidate.volatile_headers.contains(h))
        .count();
    ephemeral_count + volatile_count
}
