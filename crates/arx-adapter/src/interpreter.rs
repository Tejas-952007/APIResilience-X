//! Restricted, deterministic, pure-data `TransformOp` interpreter (`Phase 4E`).
//!
//! Executes strictly over [`serde_json::Value`] ASTs with bounded op count,
//! bounded wall-clock execution time, and zero arbitrary code, FS, or network access.

use std::time::Instant;

use serde_json::{Map, Value};

use arx_core::{
    AdapterSandbox, AdapterSpec, ArxError, ArxResult, JsonPrimitive, SandboxLimits, TransformOp,
};

use crate::validator::validate_adapter_spec;

/// Pure-data deterministic interpreter for [`AdapterSpec`].
#[derive(Debug, Default, Clone, Copy)]
pub struct RestrictedTransformInterpreter;

impl RestrictedTransformInterpreter {
    /// Apply an [`AdapterSpec`] to an HTTP status + JSON response body.
    pub fn apply_http(
        &self,
        spec: &AdapterSpec,
        status_code: u16,
        payload: &Value,
        limits: SandboxLimits,
    ) -> ArxResult<(u16, Value)> {
        if !(200..=299).contains(&status_code) {
            return Err(ArxError::AdapterRejected(format!(
                "refusing to apply adapter to non-2xx status HTTP {status_code}"
            )));
        }
        validate_adapter_spec(spec, limits)?;

        let start = Instant::now();
        let mut current_status = status_code;
        let mut doc = payload.clone();

        for op in &spec.transform_ops {
            if start.elapsed().as_millis() as u64 > limits.max_exec_ms {
                return Err(ArxError::Timeout(format!(
                    "adapter execution exceeded {} ms budget",
                    limits.max_exec_ms
                )));
            }

            match op {
                TransformOp::MapStatus { from, to } => {
                    if current_status == *from {
                        current_status = *to;
                    }
                }
                TransformOp::UnwrapEnvelope { wrapper_key } => {
                    if let Value::Object(ref map) = doc {
                        if let Some(inner) = map.get(wrapper_key) {
                            doc = inner.clone();
                        }
                    }
                }
                TransformOp::WrapEnvelope { wrapper_key } => {
                    let already_wrapped = matches!(&doc, Value::Object(m) if m.contains_key(wrapper_key) && m.len() == 1);
                    if !already_wrapped {
                        let mut outer = Map::new();
                        outer.insert(wrapper_key.clone(), doc);
                        doc = Value::Object(outer);
                    }
                }
                TransformOp::RenameField {
                    from_pointer,
                    to_pointer,
                } => {
                    apply_rename(&mut doc, from_pointer, to_pointer)?;
                }
                TransformOp::CoerceChecked {
                    pointer,
                    from_type,
                    to_type,
                } => {
                    apply_coerce(&mut doc, pointer, *from_type, *to_type)?;
                }
                TransformOp::InjectDefault {
                    pointer,
                    default_value,
                } => {
                    apply_inject_default(&mut doc, pointer, default_value)?;
                }
            }
        }

        Ok((current_status, doc))
    }
}

impl AdapterSandbox for RestrictedTransformInterpreter {
    fn apply(
        &self,
        spec: &AdapterSpec,
        payload: &Value,
        limits: SandboxLimits,
    ) -> ArxResult<Value> {
        let (_, out) = self.apply_http(spec, 200, payload, limits)?;
        Ok(out)
    }
}

fn parse_segments(ptr: &str) -> Vec<String> {
    ptr.split('/')
        .skip(1)
        .map(|s| s.replace("~1", "/").replace("~0", "~"))
        .collect()
}

fn apply_rename(doc: &mut Value, from_ptr: &str, to_ptr: &str) -> ArxResult<()> {
    let from_segs = parse_segments(from_ptr);
    let to_segs = parse_segments(to_ptr);

    // Idempotence: if destination already exists and source is absent, no-op.
    if get_at_path(doc, &from_segs).is_none() && get_at_path(doc, &to_segs).is_some() {
        return Ok(());
    }

    if let Some(val) = remove_at_path(doc, &from_segs) {
        insert_at_path(doc, &to_segs, val)?;
    }
    Ok(())
}

fn apply_coerce(
    doc: &mut Value,
    ptr: &str,
    from_type: JsonPrimitive,
    to_type: JsonPrimitive,
) -> ArxResult<()> {
    let segs = parse_segments(ptr);
    let Some(target) = get_at_path_mut(doc, &segs) else {
        return Ok(());
    };

    // Idempotence: if already target type, no-op.
    let already_target = matches!(
        (to_type, &*target),
        (JsonPrimitive::Float, Value::Number(n)) if n.is_f64()
    ) || matches!(
        (to_type, &*target),
        (JsonPrimitive::String, Value::String(_))
    );
    if already_target {
        return Ok(());
    }

    let coerced = match (from_type, to_type, &*target) {
        (JsonPrimitive::Int, JsonPrimitive::Float, Value::Number(n)) => {
            const MAX_EXACT_F64_INT: u64 = 9_007_199_254_740_992; // 2^53
            let i = n.as_i64().ok_or_else(|| {
                ArxError::AdapterRejected(format!("expected Int at '{ptr}', found {n}"))
            })?;
            if i.unsigned_abs() > MAX_EXACT_F64_INT {
                return Err(ArxError::AdapterRejected(format!(
                    "integer {i} at '{ptr}' exceeds IEEE-754 exact f64 range (|i| <= 2^53)"
                )));
            }
            let f = i as f64;
            let num = serde_json::Number::from_f64(f).ok_or_else(|| {
                ArxError::AdapterRejected(format!("non-finite float coercion at '{ptr}'"))
            })?;
            Value::Number(num)
        }
        (JsonPrimitive::Int, JsonPrimitive::String, Value::Number(n)) if n.is_i64() => {
            Value::String(n.to_string())
        }
        (JsonPrimitive::Float, JsonPrimitive::String, Value::Number(n)) if n.is_f64() => {
            Value::String(n.to_string())
        }
        (JsonPrimitive::Bool, JsonPrimitive::String, Value::Bool(b)) => {
            Value::String(b.to_string())
        }
        (_, _, actual) => {
            return Err(ArxError::AdapterRejected(format!(
                "runtime type mismatch at '{ptr}': expected {:?}, found {}",
                from_type, actual
            )));
        }
    };

    *target = coerced;
    Ok(())
}

fn apply_inject_default(doc: &mut Value, ptr: &str, default_val: &Value) -> ArxResult<()> {
    let segs = parse_segments(ptr);
    if get_at_path(doc, &segs).is_none() {
        insert_at_path(doc, &segs, default_val.clone())?;
    }
    Ok(())
}

fn get_at_path<'a>(mut cur: &'a Value, segs: &[String]) -> Option<&'a Value> {
    for seg in segs {
        cur = cur.as_object()?.get(seg)?;
    }
    Some(cur)
}

fn get_at_path_mut<'a>(mut cur: &'a mut Value, segs: &[String]) -> Option<&'a mut Value> {
    for seg in segs {
        cur = cur.as_object_mut()?.get_mut(seg)?;
    }
    Some(cur)
}

fn remove_at_path(cur: &mut Value, segs: &[String]) -> Option<Value> {
    if segs.is_empty() {
        return None;
    }
    if segs.len() == 1 {
        return cur.as_object_mut()?.remove(&segs[0]);
    }
    let parent = get_at_path_mut(cur, &segs[..segs.len() - 1])?;
    parent.as_object_mut()?.remove(&segs[segs.len() - 1])
}

fn insert_at_path(cur: &mut Value, segs: &[String], val: Value) -> ArxResult<()> {
    if segs.is_empty() {
        return Err(ArxError::AdapterRejected("empty pointer path".to_string()));
    }
    let mut node = cur;
    for seg in &segs[..segs.len() - 1] {
        let obj = node.as_object_mut().ok_or_else(|| {
            ArxError::AdapterRejected(format!("expected object while traversing '{seg}'"))
        })?;
        node = obj
            .entry(seg.clone())
            .or_insert_with(|| Value::Object(Map::new()));
    }
    let leaf_obj = node.as_object_mut().ok_or_else(|| {
        ArxError::AdapterRejected("expected parent object for destination pointer".to_string())
    })?;
    leaf_obj.insert(segs[segs.len() - 1].clone(), val);
    Ok(())
}
