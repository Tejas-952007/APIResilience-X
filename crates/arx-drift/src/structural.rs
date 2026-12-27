//! Structural drift detection: field add/remove, binomial sparse-absence gate,
//! Jaro-Winkler + type-Jaccard rename matching, nullability, and envelope wrap/unwrap.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;

use arx_core::{
    BehaviourFingerprint, CompatibilityClass, DriftDimension, DriftEvent, DriftExplanation,
    DriftKind, FieldProfile, SnapshotId,
};

use crate::fingerprint::TYPE_NULL;

/// Output of structural drift comparison between two fingerprints.
#[derive(Debug, Default)]
pub struct StructuralDiffResult {
    /// Explainable structural drift events.
    pub explanations: Vec<DriftExplanation>,
    /// Matched rename pairs `(old_path, new_path)` excluded from semantic/remove checks.
    pub renamed_pairs: BTreeSet<(String, String)>,
}

/// Detect structural drift across the primary response shapes of `baseline` and `candidate`.
pub fn detect_structural_drift(
    baseline: &BehaviourFingerprint,
    candidate: &BehaviourFingerprint,
    now_ms: i64,
) -> StructuralDiffResult {
    let mut result = StructuralDiffResult::default();
    let base_snap = SnapshotId(baseline.fingerprint_id.clone());
    let cand_snap = SnapshotId(candidate.fingerprint_id.clone());

    let Some((_, base_shape)) = primary_shape(baseline) else {
        return result;
    };
    let Some((_, cand_shape)) = primary_shape(candidate) else {
        return result;
    };

    let base_keys: BTreeSet<&String> = base_shape.keys().collect();
    let cand_keys: BTreeSet<&String> = cand_shape.keys().collect();

    let mut removed: Vec<String> = base_keys
        .difference(&cand_keys)
        .map(|s| (*s).clone())
        .collect();
    let mut added: Vec<String> = cand_keys
        .difference(&base_keys)
        .map(|s| (*s).clone())
        .collect();

    // 1. Envelope Wrap / Unwrap detection (e.g. `[*]/x` <-> `/data/records[*]/x` or `/items[*]/x`).
    if let Some((wrapper_key, wrapped)) = detect_envelope_shift(&removed, &added) {
        let ev = DriftEvent {
            event_id: format!("drf-env-{now_ms}"),
            endpoint_id: baseline.endpoint_id.clone(),
            baseline_snapshot_id: base_snap.clone(),
            current_snapshot_id: cand_snap.clone(),
            drift_kind: DriftKind::EnvelopeChanged,
            json_pointer: format!("/{wrapper_key}"),
            old_value: Some(json!({"wrapped": !wrapped})),
            new_value: Some(json!({"wrapped": wrapped, "wrapper_key": wrapper_key})),
            detected_at_ms: now_ms,
        };
        result.explanations.push(DriftExplanation {
            event: ev,
            dimension: DriftDimension::Structural,
            classification: CompatibilityClass::SoftBreaking,
            confidence: 0.93,
            rationale: format!(
                "Response array structure was {} under '/{wrapper_key}' with high path overlap",
                if wrapped { "wrapped" } else { "unwrapped" }
            ),
        });
        // Filter out envelope-shifted paths from raw add/remove noise.
        let prefix = format!("/{wrapper_key}");
        removed.retain(|p| !p.starts_with(&prefix) && !p.starts_with("[*]"));
        added.retain(|p| !p.starts_with(&prefix) && !p.starts_with("[*]"));
    }

    // 2. Deterministic Rename Matching via normalized Jaro-Winkler + type-Jaccard.
    let matches = match_renames(&removed, &added, base_shape, cand_shape);
    let mut matched_removed = BTreeSet::new();
    let mut matched_added = BTreeSet::new();

    for (idx, m) in matches.iter().enumerate() {
        matched_removed.insert(m.from.clone());
        matched_added.insert(m.to.clone());
        result.renamed_pairs.insert((m.from.clone(), m.to.clone()));

        let (class, conf) = if m.sim >= 0.85 && m.margin >= 0.12 {
            (CompatibilityClass::SoftBreaking, m.sim.min(0.97))
        } else {
            (
                CompatibilityClass::Ambiguous,
                (m.sim * 0.80).clamp(0.50, 0.84),
            )
        };

        let ev = DriftEvent {
            event_id: format!("drf-ren-{now_ms}-{idx}"),
            endpoint_id: baseline.endpoint_id.clone(),
            baseline_snapshot_id: base_snap.clone(),
            current_snapshot_id: cand_snap.clone(),
            drift_kind: DriftKind::FieldRenamed,
            json_pointer: m.from.clone(),
            old_value: Some(json!({"path": m.from})),
            new_value: Some(json!({"path": m.to, "similarity": m.sim, "margin": m.margin})),
            detected_at_ms: now_ms,
        };
        result.explanations.push(DriftExplanation {
            event: ev,
            dimension: DriftDimension::Structural,
            classification: class,
            confidence: conf,
            rationale: format!(
                "Field '{}' appears renamed to '{}' (similarity={:.2}, margin={:.2})",
                m.from, m.to, m.sim, m.margin
            ),
        });
    }

    // 3. Unmatched Removed Fields (with Binomial Sparse-Absence Gate).
    for (idx, r_path) in removed.iter().enumerate() {
        if matched_removed.contains(r_path) {
            continue;
        }
        let prof = &base_shape[r_path];
        let n_cand = candidate.sample_count.max(1) as i32;
        let p_chance = (1.0 - prof.presence_ratio).clamp(0.0, 1.0).powi(n_cand);

        let (kind, class, conf, rationale) = if prof.presence_ratio < 1.0 && p_chance > 0.05 {
            (
                DriftKind::FieldAmbiguousAbsence,
                CompatibilityClass::Ambiguous,
                0.55,
                format!(
                    "Optional field '{}' (baseline presence {:.0}%) was absent in {} sample(s) (P_chance={:.2} > 0.05)",
                    r_path,
                    prof.presence_ratio * 100.0,
                    n_cand,
                    p_chance
                ),
            )
        } else {
            (
                DriftKind::SchemaFieldRemoved,
                CompatibilityClass::HardBreaking,
                0.96,
                format!(
                    "Field '{}' (baseline presence {:.0}%) was removed with no rename match",
                    r_path,
                    prof.presence_ratio * 100.0
                ),
            )
        };

        let ev = DriftEvent {
            event_id: format!("drf-rem-{now_ms}-{idx}"),
            endpoint_id: baseline.endpoint_id.clone(),
            baseline_snapshot_id: base_snap.clone(),
            current_snapshot_id: cand_snap.clone(),
            drift_kind: kind,
            json_pointer: r_path.clone(),
            old_value: Some(json!({"presence_ratio": prof.presence_ratio})),
            new_value: None,
            detected_at_ms: now_ms,
        };
        result.explanations.push(DriftExplanation {
            event: ev,
            dimension: DriftDimension::Structural,
            classification: class,
            confidence: conf,
            rationale,
        });
    }

    // 4. Unmatched Added Fields.
    for (idx, a_path) in added.iter().enumerate() {
        if matched_added.contains(a_path) {
            continue;
        }
        let prof = &cand_shape[a_path];
        let ev = DriftEvent {
            event_id: format!("drf-add-{now_ms}-{idx}"),
            endpoint_id: baseline.endpoint_id.clone(),
            baseline_snapshot_id: base_snap.clone(),
            current_snapshot_id: cand_snap.clone(),
            drift_kind: DriftKind::SchemaFieldAdded,
            json_pointer: a_path.clone(),
            old_value: None,
            new_value: Some(json!({"type_mask": prof.type_mask})),
            detected_at_ms: now_ms,
        };
        result.explanations.push(DriftExplanation {
            event: ev,
            dimension: DriftDimension::Structural,
            classification: CompatibilityClass::NonBreaking,
            confidence: 0.96,
            rationale: format!(
                "New response field '{a_path}' added (non-breaking additive change)"
            ),
        });
    }

    // 5. Nullability Widening on Common Fields.
    for (idx, path) in base_keys.intersection(&cand_keys).enumerate() {
        let base_p = &base_shape[*path];
        let cand_p = &cand_shape[*path];
        if base_p.null_ratio == 0.0 && cand_p.null_ratio > 0.0 {
            let ev = DriftEvent {
                event_id: format!("drf-null-{now_ms}-{idx}"),
                endpoint_id: baseline.endpoint_id.clone(),
                baseline_snapshot_id: base_snap.clone(),
                current_snapshot_id: cand_snap.clone(),
                drift_kind: DriftKind::NullabilityWidened,
                json_pointer: (*path).clone(),
                old_value: Some(json!({"null_ratio": base_p.null_ratio})),
                new_value: Some(json!({"null_ratio": cand_p.null_ratio})),
                detected_at_ms: now_ms,
            };
            result.explanations.push(DriftExplanation {
                event: ev,
                dimension: DriftDimension::Structural,
                classification: CompatibilityClass::SoftBreaking,
                confidence: 0.90,
                rationale: format!(
                    "Field '{}' became nullable (null_ratio 0.00 -> {:.2})",
                    path, cand_p.null_ratio
                ),
            });
        }
    }

    result
}

/// Return the primary 2xx shape (or highest-count status shape) for comparison.
pub fn primary_shape(fp: &BehaviourFingerprint) -> Option<(u16, &BTreeMap<String, FieldProfile>)> {
    if let Some((s, m)) = fp
        .shape_by_status
        .iter()
        .find(|(&s, _)| (200..300).contains(&s))
    {
        return Some((*s, m));
    }
    fp.shape_by_status.iter().next().map(|(s, m)| (*s, m))
}

struct RenameMatch {
    from: String,
    to: String,
    sim: f64,
    margin: f64,
}

fn match_renames(
    removed: &[String],
    added: &[String],
    base_shape: &BTreeMap<String, FieldProfile>,
    cand_shape: &BTreeMap<String, FieldProfile>,
) -> Vec<RenameMatch> {
    let mut candidates: Vec<(f64, String, String)> = Vec::new();
    for r in removed {
        let r_depth = r.matches('/').count();
        for a in added {
            let a_depth = a.matches('/').count();
            if r_depth.abs_diff(a_depth) > 1 {
                continue;
            }
            let sim = rename_similarity(r, a, &base_shape[r], &cand_shape[a]);
            if sim >= 0.75 {
                candidates.push((sim, r.clone(), a.clone()));
            }
        }
    }
    candidates.sort_by(|x, y| y.0.total_cmp(&x.0));

    let mut used_r = BTreeSet::new();
    let mut used_a = BTreeSet::new();
    let mut out = Vec::new();

    for (sim, r, a) in &candidates {
        if used_r.contains(r) || used_a.contains(a) {
            continue;
        }
        let second_best = candidates
            .iter()
            .filter(|(_, cr, ca)| cr == r && ca != a)
            .map(|(s, _, _)| *s)
            .fold(0.0_f64, f64::max);
        used_r.insert(r.clone());
        used_a.insert(a.clone());
        out.push(RenameMatch {
            from: r.clone(),
            to: a.clone(),
            sim: *sim,
            margin: (*sim - second_best).max(0.0),
        });
    }
    out
}

fn rename_similarity(r: &str, a: &str, rp: &FieldProfile, ap: &FieldProfile) -> f64 {
    let leaf_r = normalize_ident(r.rsplit('/').next().unwrap_or(r));
    let leaf_a = normalize_ident(a.rsplit('/').next().unwrap_or(a));
    let jw = jaro_winkler(&leaf_r, &leaf_a).max(token_containment(&leaf_r, &leaf_a));

    let r_mask = rp.type_mask & !TYPE_NULL;
    let a_mask = ap.type_mask & !TYPE_NULL;
    let union = (r_mask | a_mask).count_ones() as f64;
    let inter = (r_mask & a_mask).count_ones() as f64;
    let type_j = if union > 0.0 { inter / union } else { 0.0 };

    let fmt_eq = if rp.format_tag == ap.format_tag {
        1.0
    } else {
        0.0
    };

    let pref_r = r.rsplit_once('/').map(|x| x.0).unwrap_or("");
    let pref_a = a.rsplit_once('/').map(|x| x.0).unwrap_or("");
    let pref_sim = if pref_r == pref_a { 1.0 } else { 0.0 };

    0.45 * jw + 0.30 * type_j + 0.15 * fmt_eq + 0.10 * pref_sim
}

fn normalize_ident(s: &str) -> String {
    s.chars()
        .filter(|c| *c != '_' && *c != '-')
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn token_containment(a: &str, b: &str) -> f64 {
    if a.len().min(b.len()) < 3 {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    if a.ends_with(b) || b.ends_with(a) {
        return 0.88;
    }
    0.0
}

/// Deterministic Jaro-Winkler string similarity in `[0.0, 1.0]`.
pub fn jaro_winkler(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let len_a = a_chars.len();
    let len_b = b_chars.len();
    if len_a == 0 || len_b == 0 {
        return 0.0;
    }

    let match_dist = (len_a.max(len_b) / 2).saturating_sub(1);
    let mut a_matched = vec![false; len_a];
    let mut b_matched = vec![false; len_b];
    let mut matches = 0usize;

    for i in 0..len_a {
        let start = i.saturating_sub(match_dist);
        let end = (i + match_dist + 1).min(len_b);
        for j in start..end {
            if !b_matched[j] && a_chars[i] == b_chars[j] {
                a_matched[i] = true;
                b_matched[j] = true;
                matches += 1;
                break;
            }
        }
    }
    if matches == 0 {
        return 0.0;
    }

    let mut k = 0usize;
    let mut transpositions = 0usize;
    for i in 0..len_a {
        if !a_matched[i] {
            continue;
        }
        while !b_matched[k] {
            k += 1;
        }
        if a_chars[i] != b_chars[k] {
            transpositions += 1;
        }
        k += 1;
    }

    let m = matches as f64;
    let jaro =
        (m / len_a as f64 + m / len_b as f64 + (m - (transpositions as f64) / 2.0) / m) / 3.0;
    let prefix = a_chars
        .iter()
        .zip(b_chars.iter())
        .take(4)
        .take_while(|(x, y)| x == y)
        .count() as f64;

    (jaro + prefix * 0.1 * (1.0 - jaro)).min(1.0)
}

fn detect_envelope_shift(removed: &[String], added: &[String]) -> Option<(String, bool)> {
    // Check if root array `[*]/k` moved under `/wrapper[*]/k` or vice-versa.
    let base_root_arr: BTreeSet<&str> = removed
        .iter()
        .filter_map(|p| p.strip_prefix("[*]/"))
        .collect();
    if !base_root_arr.is_empty() {
        for a in added {
            if let Some((prefix, _)) = a.split_once("[*]/") {
                if let Some(key) = prefix.strip_prefix('/') {
                    let cand_sub: BTreeSet<&str> = added
                        .iter()
                        .filter_map(|p| p.strip_prefix(&format!("/{key}[*]/")))
                        .collect();
                    let overlap = base_root_arr.intersection(&cand_sub).count();
                    if overlap * 5 >= base_root_arr.len() * 4 {
                        return Some((key.to_string(), true));
                    }
                }
            }
        }
    }
    None
}
