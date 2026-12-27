//! Semantic Compatibility Classification and Dependency Impact Scoring.

use std::collections::BTreeSet;

use arx_core::{
    AccessMode, CompatibilityClass, CompatibilityVerdict, DependencyGraphEdge, DriftExplanation,
    EndpointId, ImpactTier, RecommendedAction,
};

/// Assess overall compatibility, confidence, impact score, and recommended action.
pub fn assess_compatibility(
    endpoint_id: &EndpointId,
    explanations: &[DriftExplanation],
    edges: &[DependencyGraphEdge],
    now_ms: i64,
) -> CompatibilityVerdict {
    if explanations.is_empty() {
        return CompatibilityVerdict {
            verdict_id: format!("vrd-{}-{now_ms}", endpoint_id.0),
            endpoint_id: endpoint_id.clone(),
            classification: CompatibilityClass::NonBreaking,
            confidence: 1.0,
            impact_score: 0,
            impact_tier: ImpactTier::P3Low,
            breaking_reasons: Vec::new(),
            affected_consumers: Vec::new(),
            recommended_action: RecommendedAction::None,
        };
    }

    let mut worst_class = CompatibilityClass::NonBreaking;
    let mut min_breaking_conf = 1.0_f64;
    let mut has_breaking_or_ambiguous = false;
    let mut breaking_reasons = Vec::new();

    for exp in explanations {
        if exp.classification > worst_class {
            worst_class = exp.classification;
        }
        if exp.classification != CompatibilityClass::NonBreaking {
            has_breaking_or_ambiguous = true;
            min_breaking_conf = min_breaking_conf.min(exp.confidence);
            breaking_reasons.push(exp.rationale.clone());
        }
    }

    let confidence = if has_breaking_or_ambiguous {
        min_breaking_conf
    } else {
        explanations
            .iter()
            .map(|e| e.confidence)
            .fold(1.0_f64, f64::min)
    };

    // Confidence threshold gate: < 0.70 degrades SoftBreaking -> Ambiguous.
    let final_class = if worst_class == CompatibilityClass::SoftBreaking && confidence < 0.70 {
        CompatibilityClass::Ambiguous
    } else {
        worst_class
    };

    let (impact_score, affected_consumers) = compute_impact_score(explanations, edges);
    let impact_tier = ImpactTier::from_score(impact_score);

    let recommended_action = match final_class {
        CompatibilityClass::NonBreaking => {
            if explanations.is_empty() {
                RecommendedAction::None
            } else {
                RecommendedAction::Monitor
            }
        }
        CompatibilityClass::SoftBreaking => {
            if confidence >= 0.90 {
                RecommendedAction::GenerateAdapter
            } else {
                RecommendedAction::RequireHumanReview
            }
        }
        CompatibilityClass::Ambiguous => RecommendedAction::RequireHumanReview,
        CompatibilityClass::HardBreaking => RecommendedAction::BlockRelease,
    };

    CompatibilityVerdict {
        verdict_id: format!("vrd-{}-{now_ms}", endpoint_id.0),
        endpoint_id: endpoint_id.clone(),
        classification: final_class,
        confidence,
        impact_score,
        impact_tier,
        breaking_reasons,
        affected_consumers,
        recommended_action,
    }
}

fn compute_impact_score(
    explanations: &[DriftExplanation],
    edges: &[DependencyGraphEdge],
) -> (u8, Vec<String>) {
    let max_event_weight = explanations
        .iter()
        .map(|e| match e.classification {
            CompatibilityClass::NonBreaking => 0.05,
            CompatibilityClass::SoftBreaking => 0.65,
            CompatibilityClass::Ambiguous => 0.75,
            CompatibilityClass::HardBreaking => 0.95,
        })
        .fold(0.0_f64, f64::max);

    if edges.is_empty() {
        // Unknown consumer prior (0.85 scaling on breaking, 0.15 on non-breaking).
        let raw = if max_event_weight <= 0.10 {
            (max_event_weight * 100.0).round() as u8
        } else {
            (max_event_weight * 90.0).round().clamp(0.0, 100.0) as u8
        };
        return (raw, Vec::new());
    }

    let mut affected = BTreeSet::new();
    let mut max_consumer_impact = 0.0_f64;

    for edge in edges {
        let matched_weight = explanations
            .iter()
            .filter(|e| pointer_matches(&edge.json_pointer, &e.event.json_pointer))
            .map(|e| match e.classification {
                CompatibilityClass::NonBreaking => 0.0,
                CompatibilityClass::SoftBreaking => 0.65,
                CompatibilityClass::Ambiguous => 0.75,
                CompatibilityClass::HardBreaking => 1.0,
            })
            .fold(0.0_f64, f64::max);

        if matched_weight > 0.0 {
            affected.insert(edge.consumer_id.clone());
            let mode_w = match edge.access_mode {
                AccessMode::ReadRequired | AccessMode::Write => 1.0,
                AccessMode::ReadOptional => 0.45,
            };
            max_consumer_impact = max_consumer_impact.max(matched_weight * mode_w);
        }
    }

    let score = if max_consumer_impact > 0.0 {
        (max_consumer_impact * 95.0).round().clamp(0.0, 100.0) as u8
    } else {
        (max_event_weight * 35.0).round().clamp(0.0, 100.0) as u8
    };

    (score, affected.into_iter().collect())
}

fn pointer_matches(edge_ptr: &str, drift_ptr: &str) -> bool {
    drift_ptr == "/"
        || edge_ptr == drift_ptr
        || drift_ptr.starts_with(edge_ptr)
        || edge_ptr.starts_with(drift_ptr)
}
