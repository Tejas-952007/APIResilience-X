//! Shared domain data models for APIResilience-X.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Strongly-typed API endpoint identifier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EndpointId(pub String);

/// Strongly-typed schema snapshot identifier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SnapshotId(pub String);

/// Strongly-typed adapter specification identifier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AdapterId(pub String);

/// Supported HTTP methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    /// HTTP GET.
    Get,
    /// HTTP POST.
    Post,
    /// HTTP PUT.
    Put,
    /// HTTP PATCH.
    Patch,
    /// HTTP DELETE.
    Delete,
    /// HTTP HEAD.
    Head,
    /// HTTP OPTIONS.
    Options,
}

impl HttpMethod {
    /// Returns `true` if the HTTP method is idempotent by RFC 9110.
    pub fn is_idempotent(self) -> bool {
        matches!(
            self,
            Self::Get | Self::Head | Self::Options | Self::Put | Self::Delete
        )
    }
}

/// Registered upstream API endpoint definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiEndpoint {
    /// Unique endpoint identifier.
    pub endpoint_id: EndpointId,
    /// Logical upstream service name.
    pub service_name: String,
    /// HTTP method.
    pub method: HttpMethod,
    /// Route template (e.g. `/v1/orders/{order_id}`).
    pub path_template: String,
    /// Upstream base URL (`https://` enforced in production).
    pub base_url: String,
    /// Optional environment/keyring profile name (never raw secret material).
    pub auth_profile: Option<String>,
    /// Arbitrary metadata tags.
    pub tags: BTreeMap<String, String>,
}

/// Pagination envelope pattern inferred for an endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaginationStyle {
    /// No pagination detected.
    None,
    /// Opaque cursor token pagination.
    Cursor,
    /// Offset / limit / total count pagination.
    OffsetLimit,
    /// RFC 8288 `Link` header pagination.
    LinkHeader,
}

/// Inferred string format classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum FormatTag {
    /// UUID v1-v7 / ULID-like identifier.
    Uuid,
    /// RFC 3339 / ISO-8601 timestamp.
    Iso8601Timestamp,
    /// ISO-8601 calendar date (`YYYY-MM-DD`).
    Iso8601Date,
    /// Email address.
    Email,
    /// HTTP/HTTPS URI.
    Uri,
    /// String containing only digits or decimal number.
    NumericString,
    /// Hexadecimal string.
    Hex,
    /// General free text.
    FreeText,
    /// Non-string or no specific format.
    #[default]
    None,
}

/// Observed numeric min/max envelope for a JSON number field.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NumericRange {
    /// Minimum observed value.
    pub min: f64,
    /// Maximum observed value.
    pub max: f64,
}

/// Per-path statistical & structural profile inside a [`BehaviourFingerprint`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldProfile {
    /// 7-bit type mask: Null=1, Bool=2, Int=4, Float=8, String=16, Array=32, Object=64.
    pub type_mask: u8,
    /// Fraction of parent instances where this path is present `(0.0, 1.0]`.
    pub presence_ratio: f64,
    /// Fraction of present values that are `null` `[0.0, 1.0]`.
    pub null_ratio: f64,
    /// Inferred string format tag.
    pub format_tag: FormatTag,
    /// `true` when normalized Shannon entropy `>= 0.90` and format/name indicates ephemeral ID/timestamp.
    pub is_ephemeral_id: bool,
    /// Bounded discrete scalar value set when cardinality is low.
    pub enum_values: Option<BTreeSet<String>>,
    /// Numeric range if integer/float values were observed.
    pub numeric_range: Option<NumericRange>,
    /// Number of non-null observations contributing to this profile.
    pub sample_count: usize,
}

/// Detected error response envelope structure (`4xx`/`5xx`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorEnvelope {
    /// JSON Pointer to error code/type field.
    pub code_path: Option<String>,
    /// JSON Pointer to human-readable message/detail field.
    pub message_path: Option<String>,
    /// JSON Pointer to nested error details array/object.
    pub details_path: Option<String>,
}

/// Observed behavioural profile of an endpoint across probe samples.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviourFingerprint {
    /// Unique fingerprint identifier.
    pub fingerprint_id: String,
    /// Target endpoint ID.
    pub endpoint_id: EndpointId,
    /// Capture timestamp in UTC milliseconds.
    pub captured_at_ms: i64,
    /// Total observation samples aggregated into this fingerprint.
    pub sample_count: usize,
    /// Empirical HTTP status code counts.
    pub status_distribution: BTreeMap<u16, u32>,
    /// Median latency in milliseconds.
    pub latency_p50_ms: u64,
    /// 95th-percentile latency in milliseconds.
    pub latency_p95_ms: u64,
    /// 99th-percentile latency in milliseconds.
    pub latency_p99_ms: u64,
    /// Median Absolute Deviation of latency in milliseconds.
    pub latency_mad_ms: f64,
    /// Lowercased headers consistently present across responses (`>= 95%`).
    pub required_headers: Vec<String>,
    /// Volatile headers excluded from diffing.
    pub volatile_headers: Vec<String>,
    /// Observed media type.
    pub content_type: Option<String>,
    /// SHA-256 hash of normalized 4xx/5xx error keys.
    pub error_shape_hash: Option<String>,
    /// Inferred 4xx/5xx error envelope.
    pub error_envelope: Option<ErrorEnvelope>,
    /// Detected pagination pattern.
    pub pagination_style: PaginationStyle,
    /// Structural/statistical profiles keyed by HTTP status code -> generalized RFC 6901 pointer.
    pub shape_by_status: BTreeMap<u16, BTreeMap<String, FieldProfile>>,
}

/// Captured JSON Schema snapshot for an endpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SchemaSnapshot {
    /// Unique snapshot identifier.
    pub snapshot_id: SnapshotId,
    /// Target endpoint ID.
    pub endpoint_id: EndpointId,
    /// Capture timestamp in UTC milliseconds.
    pub captured_at_ms: i64,
    /// Optional request body JSON Schema (Draft 2020-12).
    pub request_schema: Option<serde_json::Value>,
    /// Response JSON Schemas keyed by HTTP status code.
    pub response_schemas_by_status: BTreeMap<u16, serde_json::Value>,
    /// SHA-256 digest of canonicalized `response_schemas_by_status`.
    pub canonical_hash: String,
}

/// Dimension/kind of detected API drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DriftKind {
    /// New field added.
    SchemaFieldAdded,
    /// Existing field removed.
    SchemaFieldRemoved,
    /// Sparse optional field absent in small sample (`P_chance > 0.05`).
    FieldAmbiguousAbsence,
    /// Candidate field rename detected.
    FieldRenamed,
    /// Field primitive/container type changed.
    TypeChanged,
    /// Field string format changed (e.g. UUID -> FreeText).
    FormatChanged,
    /// Field nullability widened.
    NullabilityWidened,
    /// Enum value added or removed.
    EnumChanged,
    /// Numeric scale/range shifted significantly (e.g. cents -> dollars).
    NumericScaleShifted,
    /// Constant/default field value changed.
    DefaultValueChanged,
    /// Response envelope wrapped or unwrapped.
    EnvelopeChanged,
    /// Pagination pattern changed.
    PaginationChanged,
    /// HTTP status code distribution shifted.
    StatusCodeChanged,
    /// Required header added or removed.
    HeaderChanged,
    /// Media content-type changed.
    ContentTypeChanged,
    /// Auth scheme or `WWW-Authenticate` challenge changed.
    AuthSchemeChanged,
    /// Latency SLA regression detected.
    LatencyRegression,
}

/// High-level intelligence dimension for a drift event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DriftDimension {
    /// JSON structure, presence, renames, envelopes.
    Structural,
    /// Types, formats, enums, numeric scale, defaults, pagination.
    Semantic,
    /// Status codes, headers, content-type, auth, latency.
    Operational,
}

/// Explainable per-event assessment attached to a drift report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriftExplanation {
    /// Underlying drift event.
    pub event: DriftEvent,
    /// Drift dimension (`Structural`, `Semantic`, `Operational`).
    pub dimension: DriftDimension,
    /// Per-event compatibility classification.
    pub classification: CompatibilityClass,
    /// Per-event confidence score in `[0.0, 1.0]`.
    pub confidence: f64,
    /// Human-readable, evidence-backed explanation.
    pub rationale: String,
}

/// Full explainable drift report produced by Phase 3 intelligence engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExplainableDriftReport {
    /// Unique report identifier.
    pub report_id: String,
    /// Target endpoint ID.
    pub endpoint_id: EndpointId,
    /// Baseline fingerprint ID.
    pub baseline_fingerprint_id: String,
    /// Candidate fingerprint ID.
    pub candidate_fingerprint_id: String,
    /// Generation timestamp in UTC milliseconds.
    pub generated_at_ms: i64,
    /// Aggregate compatibility verdict.
    pub verdict: CompatibilityVerdict,
    /// Per-event explanations ordered deterministically.
    pub explanations: Vec<DriftExplanation>,
    /// Number of benign/ephemeral variations filtered as noise.
    pub filtered_noise_count: usize,
    /// Executive summary suitable for CLI, audit logs, and dashboards.
    pub summary: String,
}

/// Single detected drift event at a canonical JSON pointer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriftEvent {
    /// Unique drift event identifier.
    pub event_id: String,
    /// Target endpoint ID.
    pub endpoint_id: EndpointId,
    /// Baseline snapshot ID.
    pub baseline_snapshot_id: SnapshotId,
    /// Current snapshot ID.
    pub current_snapshot_id: SnapshotId,
    /// Drift dimension/kind.
    pub drift_kind: DriftKind,
    /// Generalized RFC 6901 JSON Pointer (supports `[*]` array folding).
    pub json_pointer: String,
    /// Optional baseline schema fragment.
    pub old_value: Option<serde_json::Value>,
    /// Optional candidate schema fragment.
    pub new_value: Option<serde_json::Value>,
    /// Detection timestamp in UTC milliseconds.
    pub detected_at_ms: i64,
}

/// Unified 4-state semantic compatibility classification (`DEC-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CompatibilityClass {
    /// Fully backwards-compatible or benign change.
    NonBreaking,
    /// Breaking change recoverable via deterministic lossless adapter.
    SoftBreaking,
    /// Insufficient evidence or narrow disambiguation margin.
    Ambiguous,
    /// Unrecoverable breaking change or safety boundary shift.
    HardBreaking,
}

/// Unified impact severity tier (`DEC-004`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ImpactTier {
    /// Score 0..=24 (Benign).
    P3Low,
    /// Score 25..=49 (Low warning).
    P2Medium,
    /// Score 50..=79 (High, adaptable when lossless).
    P1High,
    /// Score 80..=100 (Critical, manual review or block).
    P0Critical,
}

impl ImpactTier {
    /// Map a `[0, 100]` impact score to its canonical tier (`DEC-004`).
    pub fn from_score(score: u8) -> Self {
        match score {
            0..=24 => Self::P3Low,
            25..=49 => Self::P2Medium,
            50..=79 => Self::P1High,
            _ => Self::P0Critical,
        }
    }
}

/// Recommended pipeline action from compatibility assessment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecommendedAction {
    /// No action required.
    None,
    /// Monitor passively.
    Monitor,
    /// Synthesize and validate deterministic adapter.
    GenerateAdapter,
    /// Require explicit human operator review.
    RequireHumanReview,
    /// Fail closed and block release/promotion.
    BlockRelease,
}

/// Aggregate compatibility assessment for an endpoint drift event set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompatibilityVerdict {
    /// Unique verdict identifier.
    pub verdict_id: String,
    /// Target endpoint ID.
    pub endpoint_id: EndpointId,
    /// Worst-case compatibility class.
    pub classification: CompatibilityClass,
    /// Weakest-link confidence in `[0.0, 1.0]`.
    pub confidence: f64,
    /// Aggregate blast-radius score in `0..=100`.
    pub impact_score: u8,
    /// Derived severity tier.
    pub impact_tier: ImpactTier,
    /// Human-readable breaking reasons.
    pub breaking_reasons: Vec<String>,
    /// Downstream consumer IDs impacted.
    pub affected_consumers: Vec<String>,
    /// Recommended next action.
    pub recommended_action: RecommendedAction,
}

/// Consumer criticality tier in the dependency graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CriticalityTier {
    /// Mission-critical (auth, payments, mutations).
    P0,
    /// High priority core workflow.
    P1,
    /// Standard internal service.
    P2,
    /// Low priority / analytics.
    P3,
}

/// Node kind in the consumer-endpoint dependency graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphNodeKind {
    /// Downstream consumer service.
    Consumer {
        /// Criticality tier.
        criticality: CriticalityTier,
    },
    /// Upstream API endpoint.
    Endpoint {
        /// Referenced endpoint ID.
        endpoint_id: EndpointId,
    },
}

/// Node in the dependency graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyGraphNode {
    /// Unique node identifier.
    pub node_id: String,
    /// Consumer or endpoint metadata.
    pub node_kind: GraphNodeKind,
    /// Human-readable name.
    pub name: String,
}

/// How a consumer accesses a specific JSON field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccessMode {
    /// Required read dependency.
    ReadRequired,
    /// Optional read dependency.
    ReadOptional,
    /// Write/mutation dependency.
    Write,
}

/// Provenance of a dependency edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvidenceSource {
    /// Declared in consumer contract manifest.
    ContractManifest,
    /// Extracted via static AST analysis.
    StaticAst,
    /// Observed via local proxy traffic.
    ProxyObserved,
}

/// Directed field-level usage edge from consumer to endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyGraphEdge {
    /// Unique edge identifier.
    pub edge_id: String,
    /// Consumer node ID.
    pub consumer_id: String,
    /// Target endpoint ID.
    pub endpoint_id: EndpointId,
    /// Generalized RFC 6901 JSON Pointer.
    pub json_pointer: String,
    /// Access mode.
    pub access_mode: AccessMode,
    /// Discovery source.
    pub source_evidence: EvidenceSource,
    /// Last observation timestamp in UTC milliseconds.
    pub last_seen_ms: i64,
}

/// JSON primitive types for checked lossless coercion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JsonPrimitive {
    /// Boolean.
    Bool,
    /// Signed integer.
    Int,
    /// Floating-point number.
    Float,
    /// UTF-8 string.
    String,
}

/// Pure-data declarative adapter transform AST (`DEC-005`).
///
/// Represents transformations strictly as validated data structures;
/// never executes arbitrary code or shell commands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum TransformOp {
    /// Map a 2xx HTTP status code to another 2xx status code.
    MapStatus {
        /// Observed upstream status code (must be `200..=299`).
        from: u16,
        /// Target consumer-expected status code (must be `200..=299`).
        to: u16,
    },
    /// Unwrap a single nested object envelope into the root.
    UnwrapEnvelope {
        /// Wrapper key to lift from.
        wrapper_key: String,
    },
    /// Wrap root payload into an object key.
    WrapEnvelope {
        /// Wrapper key to nest under.
        wrapper_key: String,
    },
    /// Rename/move a field between two JSON pointers.
    RenameField {
        /// Source JSON pointer.
        from_pointer: String,
        /// Destination JSON pointer.
        to_pointer: String,
    },
    /// Lossless primitive type coercion.
    CoerceChecked {
        /// Target JSON pointer.
        pointer: String,
        /// Source primitive type.
        from_type: JsonPrimitive,
        /// Target primitive type.
        to_type: JsonPrimitive,
    },
    /// Inject a schema-defined default for an optional field.
    InjectDefault {
        /// Target JSON pointer.
        pointer: String,
        /// Default JSON value.
        default_value: serde_json::Value,
    },
}

/// Validation lifecycle status of an [`AdapterSpec`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValidationStatus {
    /// Awaiting validation.
    Pending,
    /// Passed all regression invariants (`I1..I6`).
    Passed,
    /// Failed validation or rejected as unsafe.
    Failed,
}

/// Versioned, hash-pinned adapter specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdapterSpec {
    /// Unique adapter identifier.
    pub adapter_id: AdapterId,
    /// Target endpoint ID.
    pub endpoint_id: EndpointId,
    /// Baseline snapshot ID.
    pub from_snapshot_id: SnapshotId,
    /// Drifted snapshot ID.
    pub to_snapshot_id: SnapshotId,
    /// Ordered list of pure-data transform operations.
    pub transform_ops: Vec<TransformOp>,
    /// Whether atomic rollback is supported.
    pub rollback_safe: bool,
    /// Current validation status.
    pub validation_status: ValidationStatus,
    /// SHA-256 hex digest of canonicalized `transform_ops`.
    pub artifact_sha256: String,
    /// Generation timestamp in UTC milliseconds.
    pub generated_at_ms: i64,
}

/// Execution bounds for adapter sandboxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxLimits {
    /// Maximum AST operation count (default: 256).
    pub max_ops: usize,
    /// Maximum wall-clock execution time in milliseconds (default: 50 ms).
    pub max_exec_ms: u64,
    /// Maximum memory budget in bytes (default: 16 MiB).
    pub max_memory_bytes: usize,
}

impl Default for SandboxLimits {
    fn default() -> Self {
        Self {
            max_ops: 256,
            max_exec_ms: 50,
            max_memory_bytes: 16 * 1024 * 1024,
        }
    }
}

/// Input payload for appending a tamper-evident audit entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditEntryInput {
    /// Actor or subsystem emitting the event (e.g. `arx-cli`).
    pub actor: String,
    /// Action name (e.g. `STARTUP`, `MIGRATION_APPLIED`).
    pub action: String,
    /// Target resource identifier.
    pub resource_id: String,
    /// Structured event payload (must already be secret-redacted).
    pub payload: serde_json::Value,
}

/// Persisted hash-chained audit entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditEntry {
    /// Monotonic sequence number starting at 1.
    pub seq_no: u64,
    /// Unique entry identifier.
    pub entry_id: String,
    /// Timestamp in UTC milliseconds.
    pub timestamp_utc_ms: i64,
    /// Actor or subsystem.
    pub actor: String,
    /// Action name.
    pub action: String,
    /// Target resource identifier.
    pub resource_id: String,
    /// Previous entry hash (`"0000...0000"` for genesis).
    pub prev_hash: String,
    /// SHA-256 hash binding this entry to `prev_hash`.
    pub entry_hash: String,
    /// Structured event payload.
    pub payload: serde_json::Value,
}

/// Outcome classification of a single API observation attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObservationOutcome {
    /// Upstream returned a 2xx/3xx response with valid bounded payload.
    Success,
    /// Upstream returned a 4xx or 5xx HTTP status code.
    HttpError,
    /// Request exceeded configured timeout budget.
    Timeout,
    /// Transport/TLS/connection failure.
    NetworkError,
    /// Target blocked by SSRF policy.
    SsrfBlocked,
    /// Response exceeded body size or JSON depth cap.
    PayloadTooLarge,
    /// Response body was not valid JSON when JSON was expected.
    MalformedJson,
}

/// Versioned observation record captured by the Real API Observer (Phase 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiObservation {
    /// Observation schema version (currently `1`).
    pub schema_version: u32,
    /// Unique observation identifier.
    pub observation_id: String,
    /// Target endpoint identifier.
    pub endpoint_id: EndpointId,
    /// Logical upstream service identifier.
    pub service_name: String,
    /// HTTP method used.
    pub method: HttpMethod,
    /// Redacted request URL (credentials/tokens stripped).
    pub request_url_redacted: String,
    /// Sanitized request profile metadata (e.g. `scenario`, `auth_profile`).
    pub request_profile: BTreeMap<String, String>,
    /// Observed HTTP status code, if a response was received.
    pub status_code: Option<u16>,
    /// Observed `content-type` header, if present.
    pub content_type: Option<String>,
    /// Allowlisted, secret-free response headers.
    pub sanitized_headers: BTreeMap<String, String>,
    /// Bounded, secret-redacted JSON response body, if parsed.
    pub body_json: Option<serde_json::Value>,
    /// Whether the raw body was truncated/omitted due to non-JSON or size bounds.
    pub body_truncated: bool,
    /// End-to-end request latency in milliseconds.
    pub latency_ms: u64,
    /// Observation timestamp in UTC milliseconds.
    pub observed_at_ms: i64,
    /// Structured observation outcome.
    pub outcome: ObservationOutcome,
    /// Error classification tag when `outcome != Success`.
    pub error_class: Option<String>,
    /// Sanitized error message when applicable.
    pub error_message: Option<String>,
}

/// Safety tier governing adapter synthesis and approval (`Phase 4C`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AdapterSafetyClass {
    /// Lossless response-only DSL transformation.
    Tier0LosslessResponse,
    /// Requires canary / additional verification.
    Tier1CanaryRequired,
    /// Ambiguous or semantic change requiring explicit human approval.
    Tier2HumanApprovalRequired,
    /// Unsafe transformation permanently rejected by safety gates.
    UnsafeRejected,
}

/// Explicit adapter lifecycle state machine (`Phase 4G`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AdapterLifecycleState {
    /// Newly synthesized candidate proposal.
    Proposed,
    /// Undergoing AST and contract validation.
    Validating,
    /// Passed AST & regression validation.
    Validated,
    /// Waiting for explicit human approval.
    AwaitingApproval,
    /// Explicitly approved by operator (eligible for activation).
    Approved,
    /// Currently active adapter for the endpoint.
    Active,
    /// Permanently rejected (validation failure, safety gate, or operator).
    Rejected,
    /// Superseded or reverted via atomic rollback.
    RolledBack,
}

impl AdapterLifecycleState {
    /// Enforce valid state machine transitions (`Phase 4G`).
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Proposed, Self::Validating)
                | (Self::Proposed, Self::Rejected)
                | (Self::Validating, Self::Validated)
                | (Self::Validating, Self::Rejected)
                | (Self::Validated, Self::AwaitingApproval)
                | (Self::Validated, Self::Approved)
                | (Self::Validated, Self::Rejected)
                | (Self::AwaitingApproval, Self::Approved)
                | (Self::AwaitingApproval, Self::Rejected)
                | (Self::Approved, Self::Active)
                | (Self::Approved, Self::Rejected)
                | (Self::Active, Self::RolledBack)
                | (Self::RolledBack, Self::Active)
        )
    }
}

/// Full versioned adapter proposal with governance & lifecycle metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdapterProposal {
    /// Core adapter specification (ID, endpoint, transforms, SHA-256).
    pub spec: AdapterSpec,
    /// Monotonic version number per endpoint starting at 1.
    pub version: u32,
    /// Target compatibility contract identifier/hash.
    pub target_contract_hash: String,
    /// Drift event IDs that motivated this proposal.
    pub drift_event_ids: Vec<String>,
    /// Compatibility confidence in `[0.0, 1.0]`.
    pub confidence: f64,
    /// Safety classification.
    pub safety_class: AdapterSafetyClass,
    /// Current lifecycle state.
    pub lifecycle_state: AdapterLifecycleState,
    /// Operator who approved or rejected the proposal.
    pub approval_actor: Option<String>,
    /// Approval, rejection, or rollback rationale.
    pub approval_note: Option<String>,
    /// Timestamp of approval/rejection in UTC ms.
    pub decision_at_ms: Option<i64>,
    /// Previous adapter ID (for rollback chain).
    pub previous_adapter_id: Option<AdapterId>,
}

/// Outcome of a single regression test fixture execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegressionCaseResult {
    /// Fixture/case name.
    pub case_name: String,
    /// Whether the case passed all assertions.
    pub passed: bool,
    /// Failure or verification detail.
    pub detail: String,
}

/// Aggregate regression test report for an [`AdapterProposal`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegressionReport {
    /// Target adapter ID.
    pub adapter_id: AdapterId,
    /// Adapter version bound to this regression run.
    pub version: u32,
    /// Canonical SHA-256 of `transform_ops` bound to this regression run.
    pub artifact_sha256: String,
    /// Reference/hash of the consumer schema or contract used.
    pub consumer_schema_ref: String,
    /// Number of baseline fixtures verified.
    pub baseline_fixture_count: usize,
    /// Overall pass/fail verdict.
    pub passed: bool,
    /// Total fixtures executed.
    pub total_cases: usize,
    /// Passed fixtures count.
    pub passed_cases: usize,
    /// Failed fixtures count.
    pub failed_cases: usize,
    /// Per-case results.
    pub cases: Vec<RegressionCaseResult>,
    /// Execution timestamp in UTC ms.
    pub executed_at_ms: i64,
}

/// Append-only adapter lifecycle transition history entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterHistoryEntry {
    /// Sequence ID.
    pub seq_id: i64,
    /// Adapter ID.
    pub adapter_id: AdapterId,
    /// Endpoint ID.
    pub endpoint_id: EndpointId,
    /// Previous lifecycle state (`None` on initial proposal).
    pub from_state: Option<AdapterLifecycleState>,
    /// New lifecycle state.
    pub to_state: AdapterLifecycleState,
    /// Actor performing the transition.
    pub actor: String,
    /// Optional reason or note.
    pub note: Option<String>,
    /// Transition timestamp in UTC ms.
    pub changed_at_ms: i64,
}

/// Entity kind in the persistent Dependency Intelligence Graph (`Phase 5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DependencyEntityKind {
    /// External API endpoint.
    ExternalEndpoint,
    /// Specific API operation.
    ApiOperation,
    /// JSON response field/pointer.
    JsonFieldPath,
    /// Internal application component.
    AppComponent,
    /// Internal service or module.
    ServiceModule,
    /// End-to-end application workflow.
    Workflow,
    /// Downstream consumer.
    Consumer,
    /// Active adapter version.
    AdapterVersion,
}

/// Directed relationship type in the Dependency Intelligence Graph (`Phase 5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DependencyRelation {
    /// Node consumes an endpoint or service.
    Consumes,
    /// Node reads a specific JSON field path.
    ReadsField,
    /// Node writes a specific JSON field path.
    WritesField,
    /// Node depends on another component/service.
    DependsOn,
    /// Node invokes another service/operation.
    Calls,
    /// Adapter transforms an endpoint/field.
    Transforms,
    /// Node is protected by an active adapter.
    ProtectedByAdapter,
}

/// Provenance of a dependency edge (`Phase 5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DependencyEvidenceKind {
    /// Registered explicitly via CLI or API.
    ExplicitRegistration,
    /// Observed via runtime traffic.
    ObservedRuntimeAccess,
    /// Declared in a consumer contract.
    ConsumerContract,
    /// Established by an adapter transformation.
    AdapterTransformation,
    /// Derived from a verified test fixture.
    TestFixture,
    /// Manually declared by an operator.
    ManualDeclaration,
}

/// Persistent node in the Dependency Intelligence Graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyNode {
    /// Stable unique node identifier.
    pub node_id: String,
    /// Entity classification.
    pub kind: DependencyEntityKind,
    /// Human-readable name.
    pub name: String,
    /// Business criticality tier (`P0..P3`).
    pub criticality: CriticalityTier,
    /// Linked external endpoint ID when `kind == ExternalEndpoint`.
    pub endpoint_id: Option<EndpointId>,
    /// Arbitrary metadata (redacted if sensitive).
    pub metadata: BTreeMap<String, String>,
    /// Creation timestamp in UTC ms.
    pub created_at_ms: i64,
}

/// Directed, evidence-backed edge in the Dependency Intelligence Graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DependencyEdge {
    /// Stable unique edge identifier.
    pub edge_id: String,
    /// Source node ID (e.g. consumer or workflow).
    pub from_node_id: String,
    /// Target node ID (e.g. component or external endpoint).
    pub to_node_id: String,
    /// Relationship kind.
    pub relation: DependencyRelation,
    /// Optional generalized JSON Pointer for field-level dependencies.
    pub field_pointer: Option<String>,
    /// Access mode (`ReadRequired`, `ReadOptional`, `Write`).
    pub access_mode: Option<AccessMode>,
    /// Evidence provenance.
    pub evidence_kind: DependencyEvidenceKind,
    /// Structured reference to persisted evidence (`observation_id`, `adapter_id`, contract ID, etc.).
    #[serde(default)]
    pub evidence_ref: Option<String>,
    /// Evidence confidence in `[0.0, 1.0]`.
    pub confidence: f64,
    /// First observed timestamp in UTC ms.
    pub first_observed_ms: i64,
    /// Last observed timestamp in UTC ms.
    pub last_observed_ms: i64,
    /// Optional explanation or provenance note.
    pub note: Option<String>,
}

/// Adapter protection status for an impacted node (`Phase 5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProtectionStatus {
    /// All affecting drift pointers are covered by a verified ACTIVE adapter.
    FullyProtected,
    /// Some affecting drift pointers are covered; others remain exposed.
    PartiallyProtected,
    /// No verified ACTIVE adapter covers the affecting drift.
    Unprotected,
    /// Insufficient or low-confidence dependency evidence.
    Unknown,
}

/// Per-node finding from a Phase 5 impact analysis run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImpactedNodeFinding {
    /// Affected node ID.
    pub node_id: String,
    /// Affected node name.
    pub node_name: String,
    /// Affected node entity kind.
    pub node_kind: DependencyEntityKind,
    /// Node criticality tier.
    pub criticality: CriticalityTier,
    /// `true` if directly connected to the drifted endpoint; `false` if transitive.
    pub is_direct: bool,
    /// Shortest hop distance from the drifted endpoint (`1` = direct).
    pub hop_distance: usize,
    /// Raw impact score before adapter protection `[0.0, 100.0]`.
    pub raw_impact_score: f64,
    /// Residual impact score after verified active adapter protection `[0.0, 100.0]`.
    pub residual_impact_score: f64,
    /// Combined drift + dependency evidence confidence `[0.0, 1.0]`.
    pub confidence: f64,
    /// Completeness of evidence along the dependency path `[0.0, 1.0]`.
    pub evidence_completeness: f64,
    /// Adapter protection classification.
    pub protection_status: ProtectionStatus,
    /// Protecting active adapter ID, if any.
    pub protecting_adapter_id: Option<AdapterId>,
    /// Affected JSON pointers.
    pub affected_pointers: Vec<String>,
    /// Human-readable explanation of why this node is affected or protected.
    pub rationale: String,
}

/// Persistent result of a Phase 5 Dependency Impact Analysis run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImpactAnalysisRun {
    /// Unique run identifier.
    pub run_id: String,
    /// Drifted endpoint ID.
    pub endpoint_id: EndpointId,
    /// Source Phase 3 drift report ID.
    pub drift_report_id: String,
    /// Timestamp in UTC ms.
    pub analyzed_at_ms: i64,
    /// Aggregate residual impact score `0..=100`.
    pub overall_impact_score: u8,
    /// Aggregate severity tier.
    pub overall_tier: ImpactTier,
    /// Overall confidence `[0.0, 1.0]`.
    pub overall_confidence: f64,
    /// Evidence completeness across the graph `[0.0, 1.0]`.
    pub evidence_completeness: f64,
    /// Count of nodes with residual impact > 0 or direct/transitive exposure.
    pub blast_radius_count: usize,
    /// Total nodes in the graph at analysis time.
    pub total_graph_nodes: usize,
    /// Ordered per-node impact findings.
    pub findings: Vec<ImpactedNodeFinding>,
    /// Graph nodes verified to be unaffected by this drift.
    pub unaffected_node_ids: Vec<String>,
    /// `true` when reconstructed from a persisted historical snapshot rather than live state.
    #[serde(default)]
    pub is_historical_reproduction: bool,
    /// Executive summary.
    pub summary: String,
}

/// Immutable, SHA-256-verified snapshot of all inputs to a Phase 5 impact analysis run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImpactRunSnapshot {
    /// Matching run ID.
    pub run_id: String,
    /// Algorithm/model version identifier.
    pub algorithm_version: String,
    /// Persisted Phase 3 drift report input.
    pub drift_report: ExplainableDriftReport,
    /// Frozen dependency graph nodes at analysis time.
    pub nodes: Vec<DependencyNode>,
    /// Frozen dependency graph edges at analysis time.
    pub edges: Vec<DependencyEdge>,
    /// Verified active adapter input (if any) at analysis time.
    pub active_adapter: Option<AdapterProposal>,
    /// Canonical SHA-256 hex digest of `(algorithm_version, drift_report, nodes, edges, active_adapter)`.
    pub snapshot_sha256: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impact_tier_mapping_matches_dec_004() {
        assert_eq!(ImpactTier::from_score(0), ImpactTier::P3Low);
        assert_eq!(ImpactTier::from_score(24), ImpactTier::P3Low);
        assert_eq!(ImpactTier::from_score(25), ImpactTier::P2Medium);
        assert_eq!(ImpactTier::from_score(49), ImpactTier::P2Medium);
        assert_eq!(ImpactTier::from_score(50), ImpactTier::P1High);
        assert_eq!(ImpactTier::from_score(79), ImpactTier::P1High);
        assert_eq!(ImpactTier::from_score(80), ImpactTier::P0Critical);
        assert_eq!(ImpactTier::from_score(100), ImpactTier::P0Critical);
    }

    #[test]
    fn transform_op_roundtrips_via_serde_json() {
        let op = TransformOp::RenameField {
            from_pointer: "/account_id".to_string(),
            to_pointer: "/user_id".to_string(),
        };
        let raw = serde_json::to_string(&op).expect("serialize");
        let parsed: TransformOp = serde_json::from_str(&raw).expect("deserialize");
        assert_eq!(op, parsed);
    }
}
