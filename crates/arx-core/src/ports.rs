//! Port traits decoupling core domain logic from I/O, time, and persistence.

use std::collections::BTreeMap;

use async_trait::async_trait;

use crate::{
    AdapterSpec, ApiEndpoint, ApiObservation, ArxResult, AuditEntry, AuditEntryInput,
    BehaviourFingerprint, DependencyGraphEdge, DriftEvent, EndpointId, HttpMethod, SandboxLimits,
    SchemaSnapshot,
};

/// Outbound HTTP probe request DTO.
#[derive(Debug, Clone)]
pub struct ProbeRequest {
    /// Target URL.
    pub url: String,
    /// HTTP method.
    pub method: HttpMethod,
    /// Request headers.
    pub headers: BTreeMap<String, String>,
    /// Optional JSON body.
    pub body: Option<Vec<u8>>,
}

/// Outbound HTTP probe response DTO.
#[derive(Debug, Clone)]
pub struct ProbeResponse {
    /// HTTP status code.
    pub status_code: u16,
    /// Lowercased response headers.
    pub headers: BTreeMap<String, String>,
    /// Response body bytes.
    pub body: Vec<u8>,
    /// Elapsed round-trip duration in milliseconds.
    pub elapsed_ms: u64,
}

/// Outbound HTTP transport abstraction for deterministic testing.
#[async_trait]
pub trait HttpTransport: Send + Sync {
    /// Execute a bounded HTTP probe request.
    async fn execute(&self, req: ProbeRequest) -> ArxResult<ProbeResponse>;
}

/// Monotonic/UTC clock abstraction.
pub trait Clock: Send + Sync {
    /// Current UTC timestamp in milliseconds since Unix epoch.
    fn now_utc_ms(&self) -> i64;
}

/// System wall-clock implementation using `std::time::SystemTime`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_utc_ms(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}

/// Persistent state store abstraction.
pub trait StateStore: Send + Sync {
    /// Register or update an API endpoint definition.
    fn upsert_endpoint(&self, endpoint: &ApiEndpoint, now_ms: i64) -> ArxResult<()>;
    /// Retrieve an API endpoint by ID.
    fn get_endpoint(&self, endpoint_id: &EndpointId) -> ArxResult<Option<ApiEndpoint>>;
    /// Persist a versioned API observation record.
    fn save_observation(&self, obs: &ApiObservation) -> ArxResult<()>;
    /// List recent observations, optionally filtered by endpoint ID.
    fn list_observations(
        &self,
        endpoint_id: Option<&EndpointId>,
        limit: usize,
    ) -> ArxResult<Vec<ApiObservation>>;
    /// Fetch a single observation by ID.
    fn get_observation(&self, observation_id: &str) -> ArxResult<Option<ApiObservation>>;
    /// Persist a schema snapshot.
    fn save_snapshot(&self, snap: &SchemaSnapshot) -> ArxResult<()>;
    /// Retrieve the latest schema snapshot for an endpoint.
    fn latest_snapshot(&self, endpoint_id: &EndpointId) -> ArxResult<Option<SchemaSnapshot>>;
    /// Persist a behaviour fingerprint.
    fn save_fingerprint(&self, fp: &BehaviourFingerprint) -> ArxResult<()>;
    /// Retrieve the latest behaviour fingerprint for an endpoint.
    fn latest_fingerprint(
        &self,
        endpoint_id: &EndpointId,
    ) -> ArxResult<Option<BehaviourFingerprint>>;
    /// Persist detected drift events.
    fn save_drift_events(&self, events: &[DriftEvent]) -> ArxResult<()>;
    /// List consumer field usage edges for an endpoint.
    fn list_field_usages(&self, endpoint_id: &EndpointId) -> ArxResult<Vec<DependencyGraphEdge>>;
    /// Persist a validated or candidate adapter specification.
    fn save_adapter(&self, spec: &AdapterSpec) -> ArxResult<()>;
}

/// Append-only tamper-evident audit sink.
pub trait AuditSink: Send + Sync {
    /// Append a hash-chained audit entry.
    fn append(&self, entry: AuditEntryInput) -> ArxResult<AuditEntry>;

    /// Append an audit entry idempotently using a stable `event_id` for deduplication.
    fn append_idempotent(&self, _event_id: &str, entry: AuditEntryInput) -> ArxResult<AuditEntry> {
        self.append(entry)
    }
}

/// Adapter execution/validation sandbox boundary.
pub trait AdapterSandbox: Send + Sync {
    /// Apply a validated [`AdapterSpec`] to a JSON payload within resource bounds.
    fn apply(
        &self,
        spec: &AdapterSpec,
        payload: &serde_json::Value,
        limits: SandboxLimits,
    ) -> ArxResult<serde_json::Value>;
}
