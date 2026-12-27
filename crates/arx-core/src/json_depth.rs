//! Iterative, non-recursive JSON depth enforcement for untrusted payloads.

use serde_json::Value;

use crate::{ArxError, ArxResult};

/// Verify JSON nesting depth without recursion and parse into [`serde_json::Value`].
///
/// Rejects payloads whose `{` / `[` nesting exceeds `max_depth` before
/// `serde_json` allocates an AST, preventing stack overflow and AST DoS.
pub fn parse_json_bounded(bytes: &[u8], max_depth: usize) -> ArxResult<Value> {
    check_json_depth(bytes, max_depth)?;
    serde_json::from_slice(bytes)
        .map_err(|e| ArxError::Validation(format!("malformed JSON payload: {e}")))
}

/// Scan UTF-8 JSON bytes iteratively to verify nesting depth `<= max_depth`.
pub fn check_json_depth(bytes: &[u8], max_depth: usize) -> ArxResult<()> {
    let mut depth: usize = 0;
    let mut in_string = false;
    let mut escaped = false;

    for &b in bytes {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }

        match b {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > max_depth {
                    return Err(ArxError::PayloadTooLarge(format!(
                        "JSON nesting depth {depth} exceeds max_depth {max_depth}"
                    )));
                }
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nested_json(depth: usize) -> Vec<u8> {
        let mut s = String::with_capacity(depth * 2 + 2);
        for _ in 0..depth {
            s.push('[');
        }
        s.push('1');
        for _ in 0..depth {
            s.push(']');
        }
        s.into_bytes()
    }

    #[test]
    fn accepts_json_at_exact_max_depth_64() {
        let payload = nested_json(64);
        let parsed = parse_json_bounded(&payload, 64);
        assert!(parsed.is_ok(), "depth 64 must be accepted");
    }

    #[test]
    fn rejects_json_above_max_depth_64_and_deep_nesting() {
        let at_65 = nested_json(65);
        assert!(matches!(
            parse_json_bounded(&at_65, 64),
            Err(ArxError::PayloadTooLarge(_))
        ));

        let at_1000 = nested_json(1000);
        assert!(matches!(
            parse_json_bounded(&at_1000, 64),
            Err(ArxError::PayloadTooLarge(_))
        ));
    }

    #[test]
    fn ignores_braces_inside_json_strings() {
        let payload = br#"{"msg": "{{{{[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[["}"#;
        assert!(parse_json_bounded(payload, 2).is_ok());
    }
}
