//! Cycle-safe, adapter-aware Dependency Impact Intelligence Engine (`Phase 5`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use sha2::{Digest, Sha256};

use arx_core::{
    new_uuid_v4, AccessMode, AdapterId, AdapterLifecycleState, AdapterProposal, ArxError,
    ArxResult, CompatibilityClass, CriticalityTier, DependencyEdge, DependencyNode,
    DriftExplanation, DriftKind, ExplainableDriftReport, ImpactAnalysisRun, ImpactRunSnapshot,
    ImpactTier, ImpactedNodeFinding, ProtectionStatus, TransformOp, ValidationStatus,
};

const MAX_HOPS: usize = 16;
const TRANSITIVE_ATTENUATION: f64 = 0.70;
const IMPACT_ALGO_VERSION: &str = "arx-impact-v1";

/// Deterministic, cycle-safe Dependency Impact Analysis Engine.
pub struct ImpactAnalysisEngine;

#[derive(Clone)]
struct NodeImpactState {
    is_direct: bool,
    hop_distance: usize,
    raw_score: f64,
    residual_score: f64,
    confidence: f64,
    evidence_completeness: f64,
    protection_status: ProtectionStatus,
    protecting_adapter_id: Option<AdapterId>,
    affected_pointers: BTreeSet<String>,
    reasons: Vec<String>,
}

impl ImpactAnalysisEngine {
    /// Propagate a Phase 3 [`ExplainableDriftReport`] through the persistent
    /// dependency graph, accounting for verified active Phase 4 adapters.
    pub fn analyze(
        report: &ExplainableDriftReport,
        nodes: &[DependencyNode],
        edges: &[DependencyEdge],
        verified_active_adapter: Option<&AdapterProposal>,
        now_ms: i64,
    ) -> ImpactAnalysisRun {
        let run_id = format!("imp-{}-{now_ms}-{}", report.endpoint_id.0, new_uuid_v4());
        Self::analyze_internal(
            run_id,
            report,
            nodes,
            edges,
            verified_active_adapter,
            now_ms,
            false,
        )
    }

    /// Build a canonical SHA-256-verified [`ImpactRunSnapshot`] for historical reproducibility.
    pub fn build_snapshot(
        run_id: &str,
        report: &ExplainableDriftReport,
        nodes: &[DependencyNode],
        edges: &[DependencyEdge],
        verified_active_adapter: Option<&AdapterProposal>,
    ) -> ArxResult<ImpactRunSnapshot> {
        let active_adapter = verified_active_adapter
            .filter(|p| is_eligible_adapter(p, report))
            .cloned();
        let mut sorted_nodes = nodes.to_vec();
        sorted_nodes.sort_by(|a, b| a.node_id.cmp(&b.node_id));
        let mut sorted_edges = edges.to_vec();
        sorted_edges.sort_by(|a, b| a.edge_id.cmp(&b.edge_id));

        let snapshot_sha256 = compute_snapshot_sha256(
            IMPACT_ALGO_VERSION,
            report,
            &sorted_nodes,
            &sorted_edges,
            active_adapter.as_ref(),
        )?;

        Ok(ImpactRunSnapshot {
            run_id: run_id.to_string(),
            algorithm_version: IMPACT_ALGO_VERSION.to_string(),
            drift_report: report.clone(),
            nodes: sorted_nodes,
            edges: sorted_edges,
            active_adapter,
            snapshot_sha256,
        })
    }

    /// Deterministically reproduce an [`ImpactAnalysisRun`] from an immutable [`ImpactRunSnapshot`].
    pub fn reproduce_from_snapshot(
        snapshot: &ImpactRunSnapshot,
        now_ms: i64,
    ) -> ArxResult<ImpactAnalysisRun> {
        let recomputed = compute_snapshot_sha256(
            &snapshot.algorithm_version,
            &snapshot.drift_report,
            &snapshot.nodes,
            &snapshot.edges,
            snapshot.active_adapter.as_ref(),
        )?;
        if recomputed != snapshot.snapshot_sha256 {
            return Err(ArxError::Storage(format!(
                "impact snapshot SHA-256 mismatch: expected {recomputed}, got {}",
                snapshot.snapshot_sha256
            )));
        }
        Ok(Self::analyze_internal(
            snapshot.run_id.clone(),
            &snapshot.drift_report,
            &snapshot.nodes,
            &snapshot.edges,
            snapshot.active_adapter.as_ref(),
            now_ms,
            true,
        ))
    }

    fn analyze_internal(
        run_id: String,
        report: &ExplainableDriftReport,
        nodes: &[DependencyNode],
        edges: &[DependencyEdge],
        verified_active_adapter: Option<&AdapterProposal>,
        now_ms: i64,
        is_historical_reproduction: bool,
    ) -> ImpactAnalysisRun {
        let node_map: BTreeMap<&str, &DependencyNode> =
            nodes.iter().map(|n| (n.node_id.as_str(), n)).collect();

        // Only count an adapter if it is ACTIVE, Passed, approved, AND matches the drifted endpoint.
        let active_adapter = verified_active_adapter.filter(|p| is_eligible_adapter(p, report));

        let endpoint_node_ids: BTreeSet<&str> = nodes
            .iter()
            .filter(|n| {
                n.endpoint_id.as_ref() == Some(&report.endpoint_id)
                    || n.node_id == report.endpoint_id.0
            })
            .map(|n| n.node_id.as_str())
            .collect();

        let breaking_exps: Vec<&DriftExplanation> = report
            .explanations
            .iter()
            .filter(|e| e.classification != CompatibilityClass::NonBreaking)
            .collect();

        let mut states: BTreeMap<String, NodeImpactState> = BTreeMap::new();

        if !endpoint_node_ids.is_empty() && !breaking_exps.is_empty() {
            // 1. Direct Impact on nodes with edges pointing to the drifted endpoint.
            for edge in edges {
                if !endpoint_node_ids.contains(edge.to_node_id.as_str()) {
                    continue;
                }
                let Some(src_node) = node_map.get(edge.from_node_id.as_str()) else {
                    continue;
                };

                let matched: Vec<&DriftExplanation> = breaking_exps
                    .iter()
                    .copied()
                    .filter(|exp| edge_matches_drift(edge, exp))
                    .collect();

                if matched.is_empty() {
                    continue;
                }

                let crit_w = criticality_weight(src_node.criticality);
                let mode_w = match edge.access_mode.unwrap_or(AccessMode::ReadRequired) {
                    AccessMode::ReadRequired | AccessMode::Write => 1.0,
                    AccessMode::ReadOptional => 0.45,
                };

                let mut max_raw = 0.0_f64;
                let mut covered_count = 0usize;
                let mut min_conf = edge.confidence;
                let mut ptrs = BTreeSet::new();

                for exp in &matched {
                    let sev = match exp.classification {
                        CompatibilityClass::NonBreaking => 0.0,
                        CompatibilityClass::SoftBreaking => 65.0,
                        CompatibilityClass::Ambiguous => 75.0,
                        CompatibilityClass::HardBreaking => 95.0,
                    };
                    max_raw = max_raw.max(sev * crit_w * mode_w);
                    min_conf = min_conf.min(exp.confidence);
                    ptrs.insert(exp.event.json_pointer.clone());
                    if let Some(adp) = active_adapter {
                        if adapter_covers_explanation(adp, exp) {
                            covered_count += 1;
                        }
                    }
                }

                let (prot_status, residual, adp_id) = if edge.confidence < 0.50 {
                    (ProtectionStatus::Unknown, max_raw, None)
                } else if let Some(adp) = active_adapter {
                    if covered_count == matched.len() {
                        (
                            ProtectionStatus::FullyProtected,
                            0.0,
                            Some(adp.spec.adapter_id.clone()),
                        )
                    } else if covered_count > 0 {
                        let ratio = (matched.len() - covered_count) as f64 / matched.len() as f64;
                        (
                            ProtectionStatus::PartiallyProtected,
                            (max_raw * ratio).clamp(0.0, 100.0),
                            Some(adp.spec.adapter_id.clone()),
                        )
                    } else {
                        (ProtectionStatus::Unprotected, max_raw, None)
                    }
                } else {
                    (ProtectionStatus::Unprotected, max_raw, None)
                };

                let reason = format!(
                    "Direct {:?} edge '{}' ({:?}) matched {} drift finding(s); status={:?}",
                    edge.relation,
                    edge.edge_id,
                    edge.evidence_kind,
                    matched.len(),
                    prot_status
                );

                merge_node_state(
                    &mut states,
                    src_node.node_id.clone(),
                    NodeImpactState {
                        is_direct: true,
                        hop_distance: 1,
                        raw_score: max_raw,
                        residual_score: residual,
                        confidence: min_conf,
                        evidence_completeness: edge.confidence,
                        protection_status: prot_status,
                        protecting_adapter_id: adp_id,
                        affected_pointers: ptrs,
                        reasons: vec![reason],
                    },
                );
            }

            // 2. Cycle-Safe Iterative Transitive Propagation (up to MAX_HOPS = 16).
            let mut rev_adj: BTreeMap<&str, Vec<&DependencyEdge>> = BTreeMap::new();
            for edge in edges {
                rev_adj
                    .entry(edge.to_node_id.as_str())
                    .or_default()
                    .push(edge);
            }

            let mut queue: VecDeque<String> = states.keys().cloned().collect();
            while let Some(curr_id) = queue.pop_front() {
                let curr_state = states[&curr_id].clone();
                if curr_state.hop_distance >= MAX_HOPS {
                    continue;
                }
                let Some(incoming) = rev_adj.get(curr_id.as_str()) else {
                    continue;
                };
                for edge in incoming {
                    if endpoint_node_ids.contains(edge.from_node_id.as_str()) {
                        continue;
                    }
                    let Some(up_node) = node_map.get(edge.from_node_id.as_str()) else {
                        continue;
                    };

                    let next_hop = curr_state.hop_distance + 1;
                    let crit_w = criticality_weight(up_node.criticality);
                    let prop_raw =
                        (curr_state.raw_score * TRANSITIVE_ATTENUATION * crit_w).clamp(0.0, 100.0);
                    let prop_res = if edge.confidence < 0.50
                        && curr_state.protection_status == ProtectionStatus::FullyProtected
                    {
                        // Distinguish prevented upstream impact from unverified downstream uncertainty.
                        (curr_state.raw_score
                            * TRANSITIVE_ATTENUATION
                            * crit_w
                            * (1.0 - edge.confidence))
                            .clamp(0.0, 100.0)
                    } else {
                        (curr_state.residual_score * TRANSITIVE_ATTENUATION * crit_w)
                            .clamp(0.0, 100.0)
                    };
                    let prop_conf = (curr_state.confidence * edge.confidence).clamp(0.0, 1.0);
                    let prop_ev =
                        (curr_state.evidence_completeness * edge.confidence).clamp(0.0, 1.0);

                    let (prot_status, prop_adp_id) = if edge.confidence < 0.50 {
                        (ProtectionStatus::Unknown, None)
                    } else {
                        (
                            curr_state.protection_status,
                            curr_state.protecting_adapter_id.clone(),
                        )
                    };

                    let candidate_state = NodeImpactState {
                        is_direct: false,
                        hop_distance: next_hop,
                        raw_score: prop_raw,
                        residual_score: prop_res,
                        confidence: prop_conf,
                        evidence_completeness: prop_ev,
                        protection_status: prot_status,
                        protecting_adapter_id: prop_adp_id,
                        affected_pointers: curr_state.affected_pointers.clone(),
                        reasons: vec![format!(
                            "Transitive {:?} via '{}' (hop {}, attenuation {:.2})",
                            edge.relation, curr_id, next_hop, TRANSITIVE_ATTENUATION
                        )],
                    };

                    let improved = match states.get(&up_node.node_id) {
                        None => true,
                        Some(prev) => {
                            candidate_state.residual_score > prev.residual_score + 1e-6
                                || candidate_state.raw_score > prev.raw_score + 1e-6
                        }
                    };
                    if improved {
                        merge_node_state(&mut states, up_node.node_id.clone(), candidate_state);
                        queue.push_back(up_node.node_id.clone());
                    }
                }
            }
        }

        let mut findings = Vec::with_capacity(states.len());
        let mut max_residual = 0.0_f64;
        let mut min_conf = 1.0_f64;
        let mut sum_ev = 0.0_f64;
        let mut blast_radius_count = 0usize;

        for (node_id, st) in &states {
            let node = node_map[node_id.as_str()];
            max_residual = max_residual.max(st.residual_score);
            min_conf = min_conf.min(st.confidence);
            sum_ev += st.evidence_completeness;
            if st.residual_score > 0.0 {
                blast_radius_count += 1;
            }
            findings.push(ImpactedNodeFinding {
                node_id: node.node_id.clone(),
                node_name: node.name.clone(),
                node_kind: node.kind,
                criticality: node.criticality,
                is_direct: st.is_direct,
                hop_distance: st.hop_distance,
                raw_impact_score: (st.raw_score * 100.0).round() / 100.0,
                residual_impact_score: (st.residual_score * 100.0).round() / 100.0,
                confidence: (st.confidence * 100.0).round() / 100.0,
                evidence_completeness: (st.evidence_completeness * 100.0).round() / 100.0,
                protection_status: st.protection_status,
                protecting_adapter_id: st.protecting_adapter_id.clone(),
                affected_pointers: st.affected_pointers.iter().cloned().collect(),
                rationale: st.reasons.join("; "),
            });
        }

        let unaffected_node_ids: Vec<String> = nodes
            .iter()
            .filter(|n| {
                !endpoint_node_ids.contains(n.node_id.as_str()) && !states.contains_key(&n.node_id)
            })
            .map(|n| n.node_id.clone())
            .collect();

        let overall_impact_score = max_residual.round().clamp(0.0, 100.0) as u8;
        let overall_tier = ImpactTier::from_score(overall_impact_score);
        let overall_confidence = if findings.is_empty() { 1.0 } else { min_conf };
        let evidence_completeness = if findings.is_empty() {
            if endpoint_node_ids.is_empty() {
                0.0
            } else {
                1.0
            }
        } else {
            sum_ev / findings.len() as f64
        };

        let summary = if endpoint_node_ids.is_empty() {
            format!(
                "No dependency nodes registered for endpoint '{}'; blast radius unknown.",
                report.endpoint_id.0
            )
        } else if findings.is_empty() {
            format!(
                "0 graph nodes impacted by drift on '{}' ({} unrelated node(s) unaffected).",
                report.endpoint_id.0,
                unaffected_node_ids.len()
            )
        } else {
            format!(
                "Endpoint '{}' impact: score={}/100 ({:?}), exposed_nodes={}, total_findings={}, unaffected={}.",
                report.endpoint_id.0,
                overall_impact_score,
                overall_tier,
                blast_radius_count,
                findings.len(),
                unaffected_node_ids.len()
            )
        };

        ImpactAnalysisRun {
            run_id,
            endpoint_id: report.endpoint_id.clone(),
            drift_report_id: report.report_id.clone(),
            analyzed_at_ms: now_ms,
            overall_impact_score,
            overall_tier,
            overall_confidence,
            evidence_completeness,
            blast_radius_count,
            total_graph_nodes: nodes.len(),
            findings,
            unaffected_node_ids,
            is_historical_reproduction,
            summary,
        }
    }
}

fn is_eligible_adapter(adapter: &AdapterProposal, report: &ExplainableDriftReport) -> bool {
    adapter.lifecycle_state == AdapterLifecycleState::Active
        && adapter.spec.validation_status == ValidationStatus::Passed
        && adapter.approval_actor.is_some()
        && adapter.spec.endpoint_id == report.endpoint_id
}

fn compute_snapshot_sha256(
    algorithm_version: &str,
    drift_report: &ExplainableDriftReport,
    nodes: &[DependencyNode],
    edges: &[DependencyEdge],
    active_adapter: Option<&AdapterProposal>,
) -> ArxResult<String> {
    let canonical = serde_json::to_vec(&(
        algorithm_version,
        drift_report,
        nodes,
        edges,
        active_adapter,
    ))
    .map_err(|e| ArxError::Internal(format!("snapshot serialization failed: {e}")))?;
    Ok(hex::encode(Sha256::digest(&canonical)))
}

fn combine_protection(
    existing_status: ProtectionStatus,
    existing_adp: Option<AdapterId>,
    incoming_status: ProtectionStatus,
    incoming_adp: Option<AdapterId>,
) -> (ProtectionStatus, Option<AdapterId>) {
    use ProtectionStatus::{FullyProtected, PartiallyProtected, Unknown, Unprotected};
    let merged_adp = existing_adp.or(incoming_adp);
    match (existing_status, incoming_status) {
        (FullyProtected, FullyProtected) => (FullyProtected, merged_adp),
        (Unprotected, Unprotected) => (Unprotected, None),
        (Unknown, Unknown) => (Unknown, None),
        // Unknown evidence must never overwrite established Unprotected status.
        (Unprotected, Unknown) | (Unknown, Unprotected) => (Unprotected, None),
        // Mixed protected + unprotected/unknown paths yield PartiallyProtected.
        (FullyProtected | PartiallyProtected, _) | (_, FullyProtected | PartiallyProtected) => {
            (PartiallyProtected, merged_adp)
        }
    }
}

fn merge_node_state(
    states: &mut BTreeMap<String, NodeImpactState>,
    node_id: String,
    incoming: NodeImpactState,
) {
    match states.get_mut(&node_id) {
        None => {
            let mut st = incoming;
            if matches!(
                st.protection_status,
                ProtectionStatus::Unprotected | ProtectionStatus::Unknown
            ) {
                st.protecting_adapter_id = None;
            }
            states.insert(node_id, st);
        }
        Some(existing) => {
            existing.is_direct |= incoming.is_direct;
            existing.hop_distance = existing.hop_distance.min(incoming.hop_distance);
            existing.raw_score = existing.raw_score.max(incoming.raw_score);
            existing.residual_score = existing.residual_score.max(incoming.residual_score);
            existing.confidence = existing.confidence.min(incoming.confidence);
            existing.evidence_completeness = existing
                .evidence_completeness
                .min(incoming.evidence_completeness);
            let (merged_status, merged_adp) = combine_protection(
                existing.protection_status,
                existing.protecting_adapter_id.take(),
                incoming.protection_status,
                incoming.protecting_adapter_id,
            );
            existing.protection_status = merged_status;
            existing.protecting_adapter_id = merged_adp;
            existing
                .affected_pointers
                .extend(incoming.affected_pointers);
            for r in incoming.reasons {
                if !existing.reasons.contains(&r) {
                    existing.reasons.push(r);
                }
            }
        }
    }
}

fn criticality_weight(tier: CriticalityTier) -> f64 {
    match tier {
        CriticalityTier::P0 => 1.0,
        CriticalityTier::P1 => 0.85,
        CriticalityTier::P2 => 0.65,
        CriticalityTier::P3 => 0.40,
    }
}

/// Parse an RFC 6901 JSON Pointer into unescaped path segments.
/// Returns `None` for malformed pointers (missing leading `/` when non-empty or invalid `~` escape).
fn parse_rfc6901_segments(ptr: &str) -> Option<Vec<String>> {
    if ptr.is_empty() || ptr == "/" {
        return Some(Vec::new());
    }
    if !ptr.starts_with('/') {
        return None;
    }
    let mut segments = Vec::new();
    for raw in ptr[1..].split('/') {
        let mut decoded = String::with_capacity(raw.len());
        let mut chars = raw.chars();
        while let Some(ch) = chars.next() {
            if ch == '~' {
                match chars.next() {
                    Some('0') => decoded.push('~'),
                    Some('1') => decoded.push('/'),
                    _ => return None,
                }
            } else {
                decoded.push(ch);
            }
        }
        segments.push(decoded);
    }
    Some(segments)
}

fn edge_matches_drift(edge: &DependencyEdge, exp: &DriftExplanation) -> bool {
    match &edge.field_pointer {
        None => true,
        Some(ptr) => {
            let dp = &exp.event.json_pointer;
            if dp == "/" {
                return parse_rfc6901_segments(ptr).is_some();
            }
            let (Some(ptr_segs), Some(dp_segs)) =
                (parse_rfc6901_segments(ptr), parse_rfc6901_segments(dp))
            else {
                return false;
            };
            ptr_segs == dp_segs || dp_segs.starts_with(&ptr_segs) || ptr_segs.starts_with(&dp_segs)
        }
    }
}

fn adapter_covers_explanation(adapter: &AdapterProposal, exp: &DriftExplanation) -> bool {
    let dp = &exp.event.json_pointer;
    for op in &adapter.spec.transform_ops {
        match (op, exp.event.drift_kind) {
            (TransformOp::RenameField { to_pointer, .. }, DriftKind::FieldRenamed)
                if to_pointer == dp =>
            {
                return true;
            }
            (TransformOp::CoerceChecked { pointer, .. }, DriftKind::TypeChanged)
                if pointer == dp =>
            {
                return true;
            }
            (
                TransformOp::UnwrapEnvelope { .. } | TransformOp::WrapEnvelope { .. },
                DriftKind::EnvelopeChanged,
            ) => return true,
            (TransformOp::MapStatus { .. }, DriftKind::StatusCodeChanged) => return true,
            _ => {}
        }
    }
    false
}
