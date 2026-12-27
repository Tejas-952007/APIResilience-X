//! Deterministic Behaviour Fingerprinting from [`ApiObservation`] samples.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use sha2::{Digest, Sha256};

use arx_core::{
    ApiObservation, ArxError, ArxResult, BehaviourFingerprint, EndpointId, ErrorEnvelope,
    FieldProfile, FormatTag, NumericRange, PaginationStyle,
};

/// Bitmask constants for [`FieldProfile::type_mask`].
pub const TYPE_NULL: u8 = 1 << 0;
/// Boolean bit.
pub const TYPE_BOOL: u8 = 1 << 1;
/// Integer bit.
pub const TYPE_INT: u8 = 1 << 2;
/// Floating-point bit.
pub const TYPE_FLOAT: u8 = 1 << 3;
/// String bit.
pub const TYPE_STRING: u8 = 1 << 4;
/// Array bit.
pub const TYPE_ARRAY: u8 = 1 << 5;
/// Object bit.
pub const TYPE_OBJECT: u8 = 1 << 6;

const MAX_SHAPE_DEPTH: usize = 32;
const MAX_ARRAY_SAMPLE: usize = 200;
const ENUM_MAX_CARDINALITY: usize = 32;

const DEFAULT_VOLATILE_HEADERS: &[&str] = &[
    "date",
    "x-request-id",
    "x-trace-id",
    "traceparent",
    "etag",
    "cf-ray",
    "age",
    "expires",
    "x-ratelimit-remaining",
    "x-ratelimit-reset",
];

#[derive(Default)]
struct PathAccumulator {
    present_count: usize,
    null_count: usize,
    type_mask: u8,
    scalar_values: Vec<String>,
    format_counts: BTreeMap<FormatTag, usize>,
    numeric_min: Option<f64>,
    numeric_max: Option<f64>,
}

/// Deterministic builder for [`BehaviourFingerprint`].
pub struct FingerprintBuilder;

impl FingerprintBuilder {
    /// Build a [`BehaviourFingerprint`] from one or more [`ApiObservation`]s.
    pub fn from_observations(
        endpoint_id: &EndpointId,
        observations: &[ApiObservation],
        captured_at_ms: i64,
    ) -> ArxResult<BehaviourFingerprint> {
        if observations.is_empty() {
            return Err(ArxError::Validation(
                "cannot build fingerprint from 0 observations".to_string(),
            ));
        }

        let mut status_distribution: BTreeMap<u16, u32> = BTreeMap::new();
        let mut latencies: Vec<u64> = Vec::with_capacity(observations.len());
        let mut header_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut header_values: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut content_type_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut status_bodies: BTreeMap<u16, Vec<&Value>> = BTreeMap::new();
        let mut has_link_next = false;

        for obs in observations {
            latencies.push(obs.latency_ms);
            if let Some(status) = obs.status_code {
                *status_distribution.entry(status).or_insert(0) += 1;
                if let Some(body) = &obs.body_json {
                    status_bodies.entry(status).or_default().push(body);
                }
            }
            if let Some(ct) = &obs.content_type {
                let base_ct = ct
                    .split(';')
                    .next()
                    .unwrap_or(ct)
                    .trim()
                    .to_ascii_lowercase();
                if !base_ct.is_empty() {
                    *content_type_counts.entry(base_ct).or_insert(0) += 1;
                }
            }
            for (h_name, h_val) in &obs.sanitized_headers {
                let lower = h_name.to_ascii_lowercase();
                *header_counts.entry(lower.clone()).or_insert(0) += 1;
                header_values
                    .entry(lower.clone())
                    .or_default()
                    .push(h_val.clone());
                if lower == "link"
                    && (h_val.contains("rel=\"next\"") || h_val.contains("rel=\"prev\""))
                {
                    has_link_next = true;
                }
            }
        }

        latencies.sort_unstable();
        let latency_p50_ms = nearest_rank_quantile(&latencies, 0.50);
        let latency_p95_ms = nearest_rank_quantile(&latencies, 0.95);
        let latency_p99_ms = nearest_rank_quantile(&latencies, 0.99);
        let latency_mad_ms = compute_mad(&latencies, latency_p50_ms);

        let n_obs = observations.len();
        let mut required_headers = Vec::new();
        let mut volatile_headers: BTreeSet<String> = DEFAULT_VOLATILE_HEADERS
            .iter()
            .map(|s| (*s).to_string())
            .collect();

        for (h_name, count) in &header_counts {
            if let Some(vals) = header_values.get(h_name) {
                if vals.len() >= 5 && normalized_entropy(vals) >= 0.90 {
                    volatile_headers.insert(h_name.clone());
                }
            }
            if (*count as f64) / (n_obs as f64) >= 0.95 && !volatile_headers.contains(h_name) {
                required_headers.push(h_name.clone());
            }
        }

        let content_type = content_type_counts
            .into_iter()
            .max_by_key(|(_, c)| *c)
            .map(|(ct, _)| ct);

        let mut shape_by_status: BTreeMap<u16, BTreeMap<String, FieldProfile>> = BTreeMap::new();
        let mut pagination_style = if has_link_next {
            PaginationStyle::LinkHeader
        } else {
            PaginationStyle::None
        };
        let mut error_envelope: Option<ErrorEnvelope> = None;
        let mut error_shape_hash: Option<String> = None;

        for (status, bodies) in &status_bodies {
            let mut accs: BTreeMap<String, PathAccumulator> = BTreeMap::new();
            let mut parent_counts: BTreeMap<String, usize> = BTreeMap::new();
            parent_counts.insert(String::new(), bodies.len());

            for body in bodies {
                collect_shape(body, "", 0, &mut accs, &mut parent_counts);
            }

            let mut profiles = BTreeMap::new();
            for (path, acc) in accs {
                let parent_path = parent_of_pointer(&path);
                let parent_count = parent_counts
                    .get(&parent_path)
                    .copied()
                    .unwrap_or(bodies.len())
                    .max(1);
                let presence_ratio = (acc.present_count as f64 / parent_count as f64).min(1.0);
                let null_ratio = if acc.present_count > 0 {
                    acc.null_count as f64 / acc.present_count as f64
                } else {
                    0.0
                };
                let non_null_count = acc.present_count.saturating_sub(acc.null_count);
                let format_tag = acc
                    .format_counts
                    .iter()
                    .max_by_key(|(_, c)| *c)
                    .map(|(t, _)| *t)
                    .unwrap_or(FormatTag::None);

                let is_ephemeral_id = is_ephemeral_field(&path, format_tag, &acc.scalar_values);
                let enum_values = if !is_ephemeral_id && non_null_count > 0 {
                    build_enum_sketch(&acc.scalar_values, non_null_count)
                } else {
                    None
                };

                let numeric_range = match (acc.numeric_min, acc.numeric_max) {
                    (Some(min), Some(max)) => Some(NumericRange { min, max }),
                    _ => None,
                };

                profiles.insert(
                    path,
                    FieldProfile {
                        type_mask: acc.type_mask,
                        presence_ratio,
                        null_ratio,
                        format_tag,
                        is_ephemeral_id,
                        enum_values,
                        numeric_range,
                        sample_count: non_null_count,
                    },
                );
            }

            if (200..300).contains(status) && pagination_style == PaginationStyle::None {
                pagination_style = detect_pagination(&profiles);
            }
            if *status >= 400 && error_envelope.is_none() {
                error_envelope = detect_error_envelope(&profiles);
                error_shape_hash = Some(hash_shape_keys(&profiles));
            }

            shape_by_status.insert(*status, profiles);
        }

        let fp_hash = hash_fingerprint(endpoint_id, &status_distribution, &shape_by_status);
        let fingerprint_id = format!("fp-{}-{}", endpoint_id.0, &fp_hash[..12]);

        Ok(BehaviourFingerprint {
            fingerprint_id,
            endpoint_id: endpoint_id.clone(),
            captured_at_ms,
            sample_count: n_obs,
            status_distribution,
            latency_p50_ms,
            latency_p95_ms,
            latency_p99_ms,
            latency_mad_ms,
            required_headers,
            volatile_headers: volatile_headers.into_iter().collect(),
            content_type,
            error_shape_hash,
            error_envelope,
            pagination_style,
            shape_by_status,
        })
    }
}

fn collect_shape(
    value: &Value,
    path: &str,
    depth: usize,
    accs: &mut BTreeMap<String, PathAccumulator>,
    parent_counts: &mut BTreeMap<String, usize>,
) {
    if depth > MAX_SHAPE_DEPTH {
        return;
    }

    if !path.is_empty() {
        let acc = accs.entry(path.to_string()).or_default();
        acc.present_count += 1;
        match value {
            Value::Null => {
                acc.null_count += 1;
                acc.type_mask |= TYPE_NULL;
            }
            Value::Bool(b) => {
                acc.type_mask |= TYPE_BOOL;
                acc.scalar_values.push(b.to_string());
            }
            Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    acc.type_mask |= TYPE_INT;
                    let f = i as f64;
                    acc.numeric_min = Some(acc.numeric_min.map_or(f, |m| m.min(f)));
                    acc.numeric_max = Some(acc.numeric_max.map_or(f, |m| m.max(f)));
                    acc.scalar_values.push(i.to_string());
                } else if let Some(u) = n.as_u64() {
                    acc.type_mask |= TYPE_INT;
                    let f = u as f64;
                    acc.numeric_min = Some(acc.numeric_min.map_or(f, |m| m.min(f)));
                    acc.numeric_max = Some(acc.numeric_max.map_or(f, |m| m.max(f)));
                    acc.scalar_values.push(u.to_string());
                } else if let Some(f) = n.as_f64() {
                    acc.type_mask |= TYPE_FLOAT;
                    acc.numeric_min = Some(acc.numeric_min.map_or(f, |m| m.min(f)));
                    acc.numeric_max = Some(acc.numeric_max.map_or(f, |m| m.max(f)));
                    acc.scalar_values.push(f.to_string());
                }
            }
            Value::String(s) => {
                acc.type_mask |= TYPE_STRING;
                let tag = infer_format_tag(s);
                *acc.format_counts.entry(tag).or_insert(0) += 1;
                if s.len() <= 128 {
                    acc.scalar_values.push(s.clone());
                }
            }
            Value::Array(_) => {
                acc.type_mask |= TYPE_ARRAY;
            }
            Value::Object(_) => {
                acc.type_mask |= TYPE_OBJECT;
            }
        }
    }

    match value {
        Value::Object(map) => {
            if !path.is_empty() {
                *parent_counts.entry(path.to_string()).or_insert(0) += 1;
            }
            for (k, v) in map {
                let child = format!("{path}/{}", escape_pointer_token(k));
                collect_shape(v, &child, depth + 1, accs, parent_counts);
            }
        }
        Value::Array(arr) => {
            let elem_path = format!("{path}[*]");
            let step = if arr.len() > MAX_ARRAY_SAMPLE {
                (arr.len() / MAX_ARRAY_SAMPLE).max(1)
            } else {
                1
            };
            let mut sampled = 0usize;
            for item in arr.iter().step_by(step).take(MAX_ARRAY_SAMPLE) {
                sampled += 1;
                if let Value::Object(map) = item {
                    *parent_counts.entry(elem_path.clone()).or_insert(0) += 1;
                    for (k, v) in map {
                        let child = format!("{elem_path}/{}", escape_pointer_token(k));
                        collect_shape(v, &child, depth + 2, accs, parent_counts);
                    }
                } else {
                    collect_shape(item, &elem_path, depth + 1, accs, parent_counts);
                }
            }
            if sampled > 0 && !parent_counts.contains_key(&elem_path) {
                *parent_counts.entry(elem_path).or_insert(0) += sampled;
            }
        }
        _ => {}
    }
}

fn escape_pointer_token(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

fn parent_of_pointer(path: &str) -> String {
    match path.rfind('/') {
        Some(0) | None => String::new(),
        Some(idx) => path[..idx].to_string(),
    }
}

fn nearest_rank_quantile(sorted: &[u64], q: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((q * sorted.len() as f64).ceil() as usize)
        .saturating_sub(1)
        .min(sorted.len() - 1);
    sorted[idx]
}

fn compute_mad(sorted: &[u64], median: u64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let mut devs: Vec<u64> = sorted.iter().map(|&x| x.abs_diff(median)).collect();
    devs.sort_unstable();
    nearest_rank_quantile(&devs, 0.50) as f64
}

fn normalized_entropy(values: &[String]) -> f64 {
    let n = values.len();
    if n <= 1 {
        return 0.0;
    }
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for v in values {
        *counts.entry(v.as_str()).or_insert(0) += 1;
    }
    let nf = n as f64;
    let h: f64 = counts
        .values()
        .map(|&c| {
            let p = c as f64 / nf;
            -p * p.log2()
        })
        .sum();
    let max_h = nf.log2();
    if max_h <= 0.0 {
        0.0
    } else {
        (h / max_h).clamp(0.0, 1.0)
    }
}

fn is_ephemeral_field(path: &str, fmt: FormatTag, values: &[String]) -> bool {
    if values.len() < 5 {
        return false;
    }
    let h = normalized_entropy(values);
    if h < 0.90 {
        return false;
    }
    let leaf = path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    let name_match = leaf.ends_with("id")
        || leaf.ends_with("uuid")
        || leaf.ends_with("guid")
        || leaf.ends_with("nonce")
        || leaf.ends_with("_at")
        || leaf.contains("timestamp")
        || leaf.contains("request_id")
        || leaf.contains("trace");
    let fmt_match = matches!(
        fmt,
        FormatTag::Uuid | FormatTag::Iso8601Timestamp | FormatTag::Hex
    );
    name_match || fmt_match
}

fn build_enum_sketch(values: &[String], non_null_count: usize) -> Option<BTreeSet<String>> {
    if non_null_count == 0 {
        return None;
    }
    let unique: BTreeSet<String> = values.iter().cloned().collect();
    let ratio = unique.len() as f64 / non_null_count as f64;
    if unique.len() <= ENUM_MAX_CARDINALITY && (non_null_count < 20 || ratio <= 0.25) {
        Some(unique)
    } else {
        None
    }
}

/// Deterministic format inference without external regex dependencies.
pub fn infer_format_tag(s: &str) -> FormatTag {
    if s.is_empty() {
        return FormatTag::None;
    }
    if is_uuid_like(s) {
        return FormatTag::Uuid;
    }
    if is_iso8601_timestamp(s) {
        return FormatTag::Iso8601Timestamp;
    }
    if is_iso8601_date(s) {
        return FormatTag::Iso8601Date;
    }
    if s.starts_with("https://") || s.starts_with("http://") {
        return FormatTag::Uri;
    }
    if s.contains('@') && s.contains('.') && !s.contains(' ') {
        return FormatTag::Email;
    }
    if s.parse::<f64>().is_ok()
        && s.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
    {
        return FormatTag::NumericString;
    }
    if s.len() >= 16 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        return FormatTag::Hex;
    }
    FormatTag::FreeText
}

fn is_uuid_like(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b[8] == b'-'
        && b[13] == b'-'
        && b[18] == b'-'
        && b[23] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, &c)| matches!(i, 8 | 13 | 18 | 23) || c.is_ascii_hexdigit())
}

fn is_iso8601_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, &c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn is_iso8601_timestamp(s: &str) -> bool {
    s.len() >= 20 && is_iso8601_date(&s[..10]) && matches!(s.as_bytes()[10], b'T' | b' ')
}

fn detect_pagination(profiles: &BTreeMap<String, FieldProfile>) -> PaginationStyle {
    let has_array = profiles.values().any(|p| (p.type_mask & TYPE_ARRAY) != 0);
    if !has_array {
        return PaginationStyle::None;
    }
    let has_cursor = profiles.keys().any(|k| {
        let leaf = k.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
        leaf.contains("cursor") || leaf.contains("next_page_token") || leaf == "after"
    });
    if has_cursor {
        return PaginationStyle::Cursor;
    }
    let has_offset = profiles.keys().any(|k| {
        let leaf = k.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
        matches!(
            leaf.as_str(),
            "page" | "offset" | "limit" | "per_page" | "total" | "total_count"
        )
    });
    if has_offset {
        return PaginationStyle::OffsetLimit;
    }
    PaginationStyle::None
}

fn detect_error_envelope(profiles: &BTreeMap<String, FieldProfile>) -> Option<ErrorEnvelope> {
    let mut code_path = None;
    let mut message_path = None;
    let mut details_path = None;
    for path in profiles.keys() {
        let leaf = path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
        if code_path.is_none() && matches!(leaf.as_str(), "error" | "code" | "type" | "title") {
            code_path = Some(path.clone());
        } else if message_path.is_none()
            && matches!(leaf.as_str(), "message" | "detail" | "error_description")
        {
            message_path = Some(path.clone());
        } else if details_path.is_none() && matches!(leaf.as_str(), "errors" | "details") {
            details_path = Some(path.clone());
        }
    }
    if code_path.is_some() || message_path.is_some() || details_path.is_some() {
        Some(ErrorEnvelope {
            code_path,
            message_path,
            details_path,
        })
    } else {
        None
    }
}

fn hash_shape_keys(profiles: &BTreeMap<String, FieldProfile>) -> String {
    let mut hasher = Sha256::new();
    for (path, prof) in profiles {
        hasher.update(path.as_bytes());
        hasher.update([prof.type_mask]);
    }
    hex::encode(hasher.finalize())
}

fn hash_fingerprint(
    endpoint_id: &EndpointId,
    statuses: &BTreeMap<u16, u32>,
    shapes: &BTreeMap<u16, BTreeMap<String, FieldProfile>>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(endpoint_id.0.as_bytes());
    for (s, c) in statuses {
        hasher.update(s.to_le_bytes());
        hasher.update(c.to_le_bytes());
    }
    for (s, profs) in shapes {
        hasher.update(s.to_le_bytes());
        for (p, fp) in profs {
            hasher.update(p.as_bytes());
            hasher.update([fp.type_mask]);
        }
    }
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use arx_core::{HttpMethod, ObservationOutcome};
    use serde_json::json;

    fn obs_with(status: u16, latency_ms: u64, body: Value) -> ApiObservation {
        ApiObservation {
            schema_version: 1,
            observation_id: "obs-test".to_string(),
            endpoint_id: EndpointId("ep-1".to_string()),
            service_name: "svc".to_string(),
            method: HttpMethod::Get,
            request_url_redacted: "https://api.example.com/v1".to_string(),
            request_profile: BTreeMap::new(),
            status_code: Some(status),
            content_type: Some("application/json; charset=utf-8".to_string()),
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
    fn fingerprints_ephemeral_uuids_arrays_and_quantiles_deterministically() {
        let mut samples = Vec::new();
        for i in 0..6 {
            let uuid = format!("550e8400-e29b-41d4-a716-44665544000{i}");
            samples.push(obs_with(
                200,
                10 + i * 10,
                json!({
                    "request_id": uuid,
                    "items": [{"id": "a", "price": 100 + i as i64}],
                    "page": 1,
                    "total": 1
                }),
            ));
        }

        let fp =
            FingerprintBuilder::from_observations(&EndpointId("ep-1".to_string()), &samples, 5000)
                .expect("build fingerprint");

        assert_eq!(fp.sample_count, 6);
        assert_eq!(fp.pagination_style, PaginationStyle::OffsetLimit);
        assert_eq!(fp.latency_p50_ms, 30);
        assert_eq!(fp.latency_p95_ms, 60);

        let shape = fp.shape_by_status.get(&200).expect("200 shape");
        let req_id_prof = shape.get("/request_id").expect("request_id");
        assert!(req_id_prof.is_ephemeral_id);
        assert_eq!(req_id_prof.format_tag, FormatTag::Uuid);
        assert!(shape.contains_key("/items[*]/price"));
    }
}
