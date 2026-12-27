//! Real API Observer executing bounded HTTP probes and persisting
//! redacted, versioned [`ApiObservation`] records.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use serde_json::json;

use arx_core::redaction::{redact_json_secrets, redact_url_query, sanitize_error_message};
use arx_core::{
    parse_json_bounded, ApiEndpoint, ApiObservation, ArxError, ArxResult, AuditEntryInput,
    AuditSink, Clock, HttpTransport, ObservationOutcome, ProbeRequest, StateStore,
};

static OBS_SEQ: AtomicU64 = AtomicU64::new(1);

/// Explicit allowlist of safe, non-secret response headers to retain.
const SAFE_RESPONSE_HEADERS: &[&str] = &[
    "cache-control",
    "content-length",
    "content-type",
    "etag",
    "link",
    "location",
    "retry-after",
    "sunset",
    "vary",
    "www-authenticate",
    "x-api-version",
    "x-ratelimit-limit",
    "x-ratelimit-remaining",
    "x-ratelimit-reset",
];

/// Real API Observer coordinating transport, redaction, persistence, and audit.
pub struct ApiObserver<T, S, A, C>
where
    T: HttpTransport,
    S: StateStore,
    A: AuditSink,
    C: Clock,
{
    transport: Arc<T>,
    store: Arc<S>,
    audit: Arc<A>,
    clock: Arc<C>,
    json_max_depth: usize,
}

impl<T, S, A, C> ApiObserver<T, S, A, C>
where
    T: HttpTransport,
    S: StateStore,
    A: AuditSink,
    C: Clock,
{
    /// Construct a new [`ApiObserver`].
    pub fn new(
        transport: Arc<T>,
        store: Arc<S>,
        audit: Arc<A>,
        clock: Arc<C>,
        json_max_depth: usize,
    ) -> Self {
        Self {
            transport,
            store,
            audit,
            clock,
            json_max_depth,
        }
    }

    /// Execute an HTTP observation against `endpoint`, redact secrets, persist
    /// to `StateStore`, and append an audit entry.
    pub async fn observe(
        &self,
        endpoint: &ApiEndpoint,
        request_headers: BTreeMap<String, String>,
        request_body: Option<Vec<u8>>,
        request_profile: BTreeMap<String, String>,
    ) -> ArxResult<ApiObservation> {
        let full_url = join_endpoint_url(&endpoint.base_url, &endpoint.path_template);
        let redacted_url = redact_url_query(&full_url);
        let observed_at_ms = self.clock.now_utc_ms();
        let seq = OBS_SEQ.fetch_add(1, Ordering::Relaxed);
        let observation_id = format!("obs-{observed_at_ms}-{seq:04}");

        let req = ProbeRequest {
            url: full_url,
            method: endpoint.method,
            headers: request_headers,
            body: request_body,
        };

        let start = std::time::Instant::now();
        let obs = match self.transport.execute(req).await {
            Ok(resp) => {
                let sanitized_headers = filter_allowlisted_headers(&resp.headers);
                let content_type = sanitized_headers.get("content-type").cloned();
                let (body_json, body_truncated, json_err) = if resp.body.is_empty() {
                    (None, false, None)
                } else {
                    match parse_json_bounded(&resp.body, self.json_max_depth) {
                        Ok(val) => (Some(redact_json_secrets(&val)), false, None),
                        Err(e) => (None, true, Some(e)),
                    }
                };

                let (outcome, error_class, error_message) = if let Some(err) = json_err {
                    let cls = match &err {
                        ArxError::PayloadTooLarge(_) => ObservationOutcome::PayloadTooLarge,
                        _ => ObservationOutcome::MalformedJson,
                    };
                    (
                        cls,
                        Some(format!("{cls:?}")),
                        Some(sanitize_error_message(&err.to_string())),
                    )
                } else if resp.status_code >= 400 {
                    (
                        ObservationOutcome::HttpError,
                        Some(format!("HTTP_{}", resp.status_code)),
                        None,
                    )
                } else {
                    (ObservationOutcome::Success, None, None)
                };

                ApiObservation {
                    schema_version: 1,
                    observation_id,
                    endpoint_id: endpoint.endpoint_id.clone(),
                    service_name: endpoint.service_name.clone(),
                    method: endpoint.method,
                    request_url_redacted: redacted_url,
                    request_profile,
                    status_code: Some(resp.status_code),
                    content_type,
                    sanitized_headers,
                    body_json,
                    body_truncated,
                    latency_ms: resp.elapsed_ms,
                    observed_at_ms,
                    outcome,
                    error_class,
                    error_message,
                }
            }
            Err(err) => {
                let latency_ms = start.elapsed().as_millis() as u64;
                let (outcome, error_class) = classify_transport_error(&err);
                ApiObservation {
                    schema_version: 1,
                    observation_id,
                    endpoint_id: endpoint.endpoint_id.clone(),
                    service_name: endpoint.service_name.clone(),
                    method: endpoint.method,
                    request_url_redacted: redacted_url,
                    request_profile,
                    status_code: None,
                    content_type: None,
                    sanitized_headers: BTreeMap::new(),
                    body_json: None,
                    body_truncated: false,
                    latency_ms,
                    observed_at_ms,
                    outcome,
                    error_class: Some(error_class.to_string()),
                    error_message: Some(sanitize_error_message(&err.to_string())),
                }
            }
        };

        self.store.save_observation(&obs)?;
        self.audit.append(AuditEntryInput {
            actor: "arx-probe".to_string(),
            action: "OBSERVATION_RECORDED".to_string(),
            resource_id: obs.endpoint_id.0.clone(),
            payload: json!({
                "observation_id": obs.observation_id,
                "service_name": obs.service_name,
                "status_code": obs.status_code,
                "latency_ms": obs.latency_ms,
                "outcome": obs.outcome,
                "error_class": obs.error_class,
            }),
        })?;

        Ok(obs)
    }
}

fn join_endpoint_url(base_url: &str, path: &str) -> String {
    let base = base_url.trim_end_matches('/');
    let rel = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    format!("{base}{rel}")
}

fn filter_allowlisted_headers(raw: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (k, v) in raw {
        let lower = k.to_ascii_lowercase();
        if SAFE_RESPONSE_HEADERS.contains(&lower.as_str()) {
            out.insert(lower, v.clone());
        }
    }
    out
}

fn classify_transport_error(err: &ArxError) -> (ObservationOutcome, &'static str) {
    match err {
        ArxError::SsrfBlocked(_) => (ObservationOutcome::SsrfBlocked, "SSRF_BLOCKED"),
        ArxError::Timeout(_) => (ObservationOutcome::Timeout, "TIMEOUT"),
        ArxError::PayloadTooLarge(_) => (ObservationOutcome::PayloadTooLarge, "PAYLOAD_TOO_LARGE"),
        _ => (ObservationOutcome::NetworkError, "NETWORK_ERROR"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arx_core::{AuditEntry, AuditEntryInput, HttpMethod, ProbeResponse, SystemClock};
    use std::sync::Mutex;

    struct FailingTransport;
    #[async_trait::async_trait]
    impl HttpTransport for FailingTransport {
        async fn execute(&self, _req: ProbeRequest) -> ArxResult<ProbeResponse> {
            Err(ArxError::Network(
                "error sending request for url (https://alice:s3cr3t@api.example.com/v1?token=tok_xyz)".to_string(),
            ))
        }
    }

    struct MemStore(Mutex<Vec<ApiObservation>>);
    impl StateStore for MemStore {
        fn upsert_endpoint(&self, _ep: &ApiEndpoint, _now: i64) -> ArxResult<()> {
            Ok(())
        }
        fn get_endpoint(&self, _id: &arx_core::EndpointId) -> ArxResult<Option<ApiEndpoint>> {
            Ok(None)
        }
        fn save_observation(&self, obs: &ApiObservation) -> ArxResult<()> {
            self.0.lock().unwrap().push(obs.clone());
            Ok(())
        }
        fn list_observations(
            &self,
            _id: Option<&arx_core::EndpointId>,
            _l: usize,
        ) -> ArxResult<Vec<ApiObservation>> {
            Ok(vec![])
        }
        fn get_observation(&self, _id: &str) -> ArxResult<Option<ApiObservation>> {
            Ok(None)
        }
        fn save_snapshot(&self, _s: &arx_core::SchemaSnapshot) -> ArxResult<()> {
            Ok(())
        }
        fn latest_snapshot(
            &self,
            _id: &arx_core::EndpointId,
        ) -> ArxResult<Option<arx_core::SchemaSnapshot>> {
            Ok(None)
        }
        fn save_fingerprint(&self, _fp: &arx_core::BehaviourFingerprint) -> ArxResult<()> {
            Ok(())
        }
        fn latest_fingerprint(
            &self,
            _id: &arx_core::EndpointId,
        ) -> ArxResult<Option<arx_core::BehaviourFingerprint>> {
            Ok(None)
        }
        fn save_drift_events(&self, _e: &[arx_core::DriftEvent]) -> ArxResult<()> {
            Ok(())
        }
        fn list_field_usages(
            &self,
            _id: &arx_core::EndpointId,
        ) -> ArxResult<Vec<arx_core::DependencyGraphEdge>> {
            Ok(vec![])
        }
        fn save_adapter(&self, _a: &arx_core::AdapterSpec) -> ArxResult<()> {
            Ok(())
        }
    }

    struct MemAudit;
    impl AuditSink for MemAudit {
        fn append(&self, input: AuditEntryInput) -> ArxResult<AuditEntry> {
            Ok(AuditEntry {
                seq_no: 1,
                entry_id: "aud-1".to_string(),
                timestamp_utc_ms: 0,
                actor: input.actor,
                action: input.action,
                resource_id: input.resource_id,
                prev_hash: "0".repeat(64),
                entry_hash: "1".repeat(64),
                payload: input.payload,
            })
        }
    }

    #[tokio::test]
    async fn transport_error_message_is_sanitized_before_persistence() {
        let store = Arc::new(MemStore(Mutex::new(Vec::new())));
        let observer = ApiObserver::new(
            Arc::new(FailingTransport),
            Arc::clone(&store),
            Arc::new(MemAudit),
            Arc::new(SystemClock),
            64,
        );
        let ep = ApiEndpoint {
            endpoint_id: arx_core::EndpointId("ep-1".to_string()),
            service_name: "test".to_string(),
            method: HttpMethod::Get,
            path_template: "/v1?token=tok_xyz".to_string(),
            base_url: "https://alice:s3cr3t@api.example.com".to_string(),
            auth_profile: None,
            tags: BTreeMap::new(),
        };

        let obs = observer
            .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
            .await
            .expect("observe records error");
        let msg = obs.error_message.as_deref().unwrap();
        assert!(!msg.contains("s3cr3t"));
        assert!(!msg.contains("tok_xyz"));
        assert!(msg.contains("token=REDACTED"));
    }
}
