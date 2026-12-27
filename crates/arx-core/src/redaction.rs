//! Secret and PII redaction utilities.
//!
//! Ensures sensitive headers, query parameters, and JSON fields are never
//! persisted to SQLite or emitted in structured logs.

use std::fmt;

use serde_json::Value;
use url::Url;

const SENSITIVE_KEYS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "x-auth-token",
    "api_key",
    "apikey",
    "token",
    "secret",
    "password",
    "signature",
    "jwt",
    "session",
];

/// Wrapper around sensitive string material whose [`fmt::Debug`] and
/// [`fmt::Display`] implementations always emit `"[REDACTED]"`.
#[derive(Clone, PartialEq, Eq)]
pub struct RedactedString(String);

impl RedactedString {
    /// Wrap a sensitive string.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Expose the inner secret strictly at authorized transport boundaries.
    pub fn expose_secret(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for RedactedString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl fmt::Display for RedactedString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

/// Returns `true` if a key or header name is considered sensitive.
pub fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    SENSITIVE_KEYS
        .iter()
        .any(|needle| lower == *needle || lower.contains(needle))
}

/// Redact a header value if its header name is sensitive.
pub fn redact_header_value<'a>(name: &str, value: &'a str) -> &'a str {
    if is_sensitive_key(name) {
        "[REDACTED]"
    } else {
        value
    }
}

/// Redact sensitive query parameters and embedded credentials from a URL string.
pub fn redact_url_query(raw_url: &str) -> String {
    let Ok(mut parsed) = Url::parse(raw_url) else {
        return "[INVALID_URL]".to_string();
    };
    if !parsed.username().is_empty() {
        let _ = parsed.set_username("REDACTED");
    }
    if parsed.password().is_some() {
        let _ = parsed.set_password(Some("REDACTED"));
    }
    if parsed.query().is_none() {
        return parsed.to_string();
    }
    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .map(|(k, v)| {
            if is_sensitive_key(&k) {
                (k.into_owned(), "REDACTED".to_string())
            } else {
                (k.into_owned(), v.into_owned())
            }
        })
        .collect();
    {
        let mut qp = parsed.query_pairs_mut();
        qp.clear();
        for (k, v) in pairs {
            qp.append_pair(&k, &v);
        }
    }
    parsed.to_string()
}

/// Recursively redact sensitive keys in a JSON value before logging/storage.
pub fn redact_json_secrets(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::with_capacity(map.len());
            for (k, v) in map {
                if is_sensitive_key(k) {
                    out.insert(k.clone(), Value::String("[REDACTED]".to_string()));
                } else {
                    out.insert(k.clone(), redact_json_secrets(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(redact_json_secrets).collect()),
        other => other.clone(),
    }
}

/// Sanitize error strings so embedded URLs, credentials, query tokens, or
/// Bearer secrets never leak into persisted observations or logs.
pub fn sanitize_error_message(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;

    while let Some(pos) = rest.find("http://").or_else(|| rest.find("https://")) {
        // Pick whichever scheme appears earliest.
        let http_pos = rest.find("http://");
        let https_pos = rest.find("https://");
        let start = match (http_pos, https_pos) {
            (Some(a), Some(b)) => a.min(b),
            _ => pos,
        };
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let end = after
            .find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '\'' | '"' | ','))
            .unwrap_or(after.len());
        out.push_str(&redact_url_query(&after[..end]));
        rest = &after[end..];
    }
    out.push_str(rest);

    // Redact inline Bearer tokens if present.
    if let Some(b_pos) = out.to_ascii_lowercase().find("bearer ") {
        let prefix = &out[..b_pos + 7];
        let tail = &out[b_pos + 7..];
        let tok_end = tail
            .find(|c: char| c.is_whitespace() || matches!(c, ')' | '\'' | '"' | ','))
            .unwrap_or(tail.len());
        return format!("{prefix}[REDACTED]{}", &tail[tok_end..]);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn redacted_string_never_leaks_in_debug_or_display() {
        let secret = RedactedString::new("sk_live_super_secret_123");
        assert_eq!(format!("{secret}"), "[REDACTED]");
        assert_eq!(format!("{secret:?}"), "[REDACTED]");
        assert_eq!(secret.expose_secret(), "sk_live_super_secret_123");
    }

    #[test]
    fn sensitive_headers_and_query_params_are_redacted() {
        assert_eq!(
            redact_header_value("Authorization", "Bearer abc"),
            "[REDACTED]"
        );
        assert_eq!(
            redact_header_value("Content-Type", "application/json"),
            "application/json"
        );
        let sanitized = redact_url_query("https://api.example.com/v1/items?api_key=xyz&page=2");
        assert_eq!(
            sanitized,
            "https://api.example.com/v1/items?api_key=REDACTED&page=2"
        );
    }

    #[test]
    fn json_secrets_are_redacted_recursively() {
        let input = json!({"user": "alice", "nested": {"access_token": "tok_123", "ok": true}});
        let output = redact_json_secrets(&input);
        assert_eq!(output["user"], "alice");
        assert_eq!(output["nested"]["access_token"], "[REDACTED]");
        assert_eq!(output["nested"]["ok"], true);
    }

    #[test]
    fn sanitize_error_message_redacts_embedded_urls_and_bearer_tokens() {
        let raw = "error sending request for url (https://usr:pw123@api.example.com/v1?api_key=sk_999&page=2): connection refused";
        let clean = sanitize_error_message(raw);
        assert!(!clean.contains("pw123"));
        assert!(!clean.contains("sk_999"));
        assert!(clean.contains("api_key=REDACTED"));
        assert!(clean.contains("connection refused"));

        let bearer = sanitize_error_message("auth failed: Bearer eyJhbGciOiJIUzI1NiJ9");
        assert_eq!(bearer, "auth failed: Bearer [REDACTED]");
    }
}
