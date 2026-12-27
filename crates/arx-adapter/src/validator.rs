//! Fail-closed `TransformOp` AST validator (`Phase 4D`).

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

use arx_core::{AdapterSpec, ArxError, ArxResult, JsonPrimitive, SandboxLimits, TransformOp};

const SENSITIVE_DEFAULT_TOKENS: &[&str] = &[
    "token",
    "secret",
    "password",
    "auth",
    "amount",
    "price",
    "balance",
    "role",
    "is_admin",
    "permission",
    "currency",
];

/// Compute versioned deterministic SHA-256 hex digest of canonicalized `transform_ops`.
pub fn compute_ops_sha256(ops: &[TransformOp]) -> ArxResult<String> {
    let raw = serde_json::to_string(ops).map_err(|e| ArxError::Internal(e.to_string()))?;
    let mut hasher = Sha256::new();
    hasher.update(b"arx-transform-v1:");
    hasher.update(raw.as_bytes());
    Ok(hex::encode(hasher.finalize()))
}

/// Validate that an [`AdapterSpec`] obeys all structural, integrity, and safety invariants.
pub fn validate_adapter_spec(spec: &AdapterSpec, limits: SandboxLimits) -> ArxResult<()> {
    if spec.artifact_sha256.len() != 64
        || !spec.artifact_sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(ArxError::AdapterRejected(
            "malformed artifact_sha256: expected 64 hex characters".to_string(),
        ));
    }
    let expected_sha = compute_ops_sha256(&spec.transform_ops)?;
    if !constant_time_eq(expected_sha.as_bytes(), spec.artifact_sha256.as_bytes()) {
        return Err(ArxError::AdapterRejected(format!(
            "artifact_sha256 mismatch: expected {}, got {}",
            expected_sha, spec.artifact_sha256
        )));
    }

    if spec.transform_ops.len() > limits.max_ops {
        return Err(ArxError::AdapterRejected(format!(
            "transform_ops count {} exceeds limit {}",
            spec.transform_ops.len(),
            limits.max_ops
        )));
    }

    let mut seen_destinations: BTreeSet<String> = BTreeSet::new();
    let mut rename_pairs: BTreeSet<(String, String)> = BTreeSet::new();
    let mut unwrapped_keys: BTreeSet<String> = BTreeSet::new();
    let mut wrapped_keys: BTreeSet<String> = BTreeSet::new();

    for op in &spec.transform_ops {
        match op {
            TransformOp::MapStatus { from, to } => {
                if !(200..=299).contains(from) || !(200..=299).contains(to) {
                    return Err(ArxError::AdapterRejected(format!(
                        "MapStatus restricted to 2xx->2xx, got {from}->{to}"
                    )));
                }
            }
            TransformOp::UnwrapEnvelope { wrapper_key } => {
                validate_wrapper_key(wrapper_key)?;
                if wrapped_keys.contains(wrapper_key) {
                    return Err(ArxError::AdapterRejected(format!(
                        "conflicting WrapEnvelope and UnwrapEnvelope on '{wrapper_key}'"
                    )));
                }
                unwrapped_keys.insert(wrapper_key.clone());
            }
            TransformOp::WrapEnvelope { wrapper_key } => {
                validate_wrapper_key(wrapper_key)?;
                if unwrapped_keys.contains(wrapper_key) {
                    return Err(ArxError::AdapterRejected(format!(
                        "conflicting UnwrapEnvelope and WrapEnvelope on '{wrapper_key}'"
                    )));
                }
                wrapped_keys.insert(wrapper_key.clone());
            }
            TransformOp::RenameField {
                from_pointer,
                to_pointer,
            } => {
                validate_json_pointer(from_pointer)?;
                validate_json_pointer(to_pointer)?;
                if from_pointer == to_pointer {
                    return Err(ArxError::AdapterRejected(format!(
                        "no-op self-rename at '{from_pointer}'"
                    )));
                }
                if !seen_destinations.insert(to_pointer.clone()) {
                    return Err(ArxError::AdapterRejected(format!(
                        "conflicting writes to destination pointer '{to_pointer}'"
                    )));
                }
                if rename_pairs.contains(&(to_pointer.clone(), from_pointer.clone())) {
                    return Err(ArxError::AdapterRejected(format!(
                        "cyclic rename detected between '{from_pointer}' and '{to_pointer}'"
                    )));
                }
                rename_pairs.insert((from_pointer.clone(), to_pointer.clone()));
            }
            TransformOp::CoerceChecked {
                pointer,
                from_type,
                to_type,
            } => {
                validate_json_pointer(pointer)?;
                let is_lossless = matches!(
                    (from_type, to_type),
                    (JsonPrimitive::Int, JsonPrimitive::Float)
                        | (JsonPrimitive::Int, JsonPrimitive::String)
                        | (JsonPrimitive::Float, JsonPrimitive::String)
                        | (JsonPrimitive::Bool, JsonPrimitive::String)
                );
                if !is_lossless {
                    return Err(ArxError::AdapterRejected(format!(
                        "unsafe or non-lossless coercion {:?} -> {:?} is forbidden",
                        from_type, to_type
                    )));
                }
            }
            TransformOp::InjectDefault { pointer, .. } => {
                validate_json_pointer(pointer)?;
                let lower = pointer.to_ascii_lowercase();
                if SENSITIVE_DEFAULT_TOKENS.iter().any(|t| lower.contains(t)) {
                    return Err(ArxError::AdapterRejected(format!(
                        "InjectDefault forbidden on sensitive/financial pointer '{pointer}'"
                    )));
                }
                if !seen_destinations.insert(pointer.clone()) {
                    return Err(ArxError::AdapterRejected(format!(
                        "conflicting writes to destination pointer '{pointer}'"
                    )));
                }
            }
        }
    }

    Ok(())
}

fn validate_wrapper_key(key: &str) -> ArxResult<()> {
    if key.is_empty() || key.len() > 128 || key.contains('/') || key == ".." {
        return Err(ArxError::AdapterRejected(format!(
            "invalid envelope wrapper_key '{key}'"
        )));
    }
    Ok(())
}

/// Validate an RFC 6901 JSON Pointer strictly.
pub fn validate_json_pointer(ptr: &str) -> ArxResult<()> {
    if !ptr.starts_with('/') || ptr.len() > 512 || ptr == "/" {
        return Err(ArxError::AdapterRejected(format!(
            "invalid JSON pointer '{ptr}'"
        )));
    }
    for seg in ptr.split('/').skip(1) {
        if seg == ".." || seg.is_empty() {
            return Err(ArxError::AdapterRejected(format!(
                "invalid segment in JSON pointer '{ptr}'"
            )));
        }
        if seg.contains('*') || seg.contains('[') || seg.contains(']') {
            return Err(ArxError::AdapterRejected(format!(
                "array wildcard or bracket segment '{seg}' is not supported in Phase 4 TransformOp"
            )));
        }
    }
    let bytes = ptr.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_control() {
            return Err(ArxError::AdapterRejected(
                "JSON pointer contains control characters".to_string(),
            ));
        }
        if bytes[i] == b'~' {
            match bytes.get(i + 1) {
                Some(b'0') | Some(b'1') => i += 2,
                _ => {
                    return Err(ArxError::AdapterRejected(format!(
                        "invalid RFC 6901 escape in JSON pointer '{ptr}'"
                    )));
                }
            }
        } else {
            i += 1;
        }
    }
    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
