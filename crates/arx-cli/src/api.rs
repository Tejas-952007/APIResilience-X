//! Axum Control Plane API (`/api/*`) and static Web Console serving for Phase 6.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::simulator::SimScenario;
use arx_adapter::{
    compute_ops_sha256, validate_adapter_spec, AdapterSynthesizer, RegressionEngine,
    RestrictedTransformInterpreter,
};
use arx_core::{
    AccessMode, AdapterId, AdapterLifecycleState, AdapterSandbox, ApiEndpoint, ArxConfig, ArxError,
    AuditEntryInput, AuditSink, Clock, CriticalityTier, DependencyEdge, DependencyEntityKind,
    DependencyEvidenceKind, DependencyNode, DependencyRelation, EndpointId, HttpMethod,
    SandboxLimits, StateStore, SystemClock, ValidationStatus,
};
use arx_drift::{BehaviouralDriftEngine, FingerprintBuilder, ImpactAnalysisEngine};
use arx_probe::{validate_outbound_url, ApiObserver, BoundedHttpClient};
use arx_store::{JsonlAuditSink, SqliteStore};

/// Loopback-only simulator control URLs for Phase 7C browser-first management.
#[derive(Clone, Debug)]
pub struct SimTargets {
    /// Customer simulator base URL.
    pub customer_url: String,
    /// Payment simulator base URL.
    pub payment_url: String,
    /// Inventory simulator base URL.
    pub inventory_url: String,
}

impl Default for SimTargets {
    fn default() -> Self {
        Self {
            customer_url: "http://127.0.0.1:9101".to_string(),
            payment_url: "http://127.0.0.1:9102".to_string(),
            inventory_url: "http://127.0.0.1:9103".to_string(),
        }
    }
}

/// Shared state for `/api/*` handlers.
#[derive(Clone)]
pub struct ApiState {
    /// SQLite operational store.
    pub store: Arc<SqliteStore>,
    /// Tamper-evident audit sink.
    pub audit: Arc<JsonlAuditSink>,
    /// Runtime configuration (including SSRF / local HTTP policy).
    pub cfg: ArxConfig,
    /// Bounded localhost-only simulator targets.
    pub sim_targets: SimTargets,
}

/// Build the `/api/*` control plane and static UI router.
pub fn api_router(state: ApiState) -> Router {
    Router::new()
        .route("/api/overview", get(overview_handler))
        .route("/api/sim/services", get(sim_services_handler))
        .route("/api/sim/scenario", post(sim_set_scenario_handler))
        .route("/api/sim/reset", post(sim_reset_handler))
        .route(
            "/api/endpoints",
            get(endpoints_handler).post(register_endpoint_handler),
        )
        .route("/api/observe", post(observe_handler))
        .route("/api/observations", get(observations_handler))
        .route("/api/fingerprint", post(fingerprint_handler))
        .route("/api/diff", get(diff_handler))
        .route("/api/dependencies", get(dependencies_handler))
        .route(
            "/api/dependencies/nodes",
            post(register_dependency_node_handler),
        )
        .route(
            "/api/dependencies/edges",
            post(register_dependency_edge_handler),
        )
        .route("/api/impact/analyze", post(impact_analyze_handler))
        .route("/api/impact/history", get(impact_history_handler))
        .route("/api/impact/reproduce", post(impact_reproduce_handler))
        .route("/api/adapters", get(adapters_handler))
        .route("/api/adapters/propose", post(adapter_propose_handler))
        .route("/api/adapters/:id/validate", post(adapter_validate_handler))
        .route("/api/adapters/:id/regress", post(adapter_regress_handler))
        .route("/api/adapters/:id/approve", post(adapter_approve_handler))
        .route("/api/adapters/:id/reject", post(adapter_reject_handler))
        .route("/api/adapters/:id/activate", post(adapter_activate_handler))
        .route("/api/adapters/rollback", post(adapter_rollback_handler))
        .route("/api/adapters/apply", post(adapter_apply_handler))
        .route("/api/audit", get(audit_handler))
        .route("/", get(ui_index_handler))
        .route("/assets/:file", get(ui_asset_handler))
        .fallback(api_fallback_handler)
        .with_state(state)
}

async fn api_fallback_handler() -> Response {
    api_err(StatusCode::NOT_FOUND, "endpoint or route not found")
}

struct SimServiceMeta {
    service_id: &'static str,
    label: &'static str,
    supported: &'static [&'static str],
}

const SIM_SERVICES: &[SimServiceMeta] = &[
    SimServiceMeta {
        service_id: "customer",
        label: "Customer API",
        supported: &[
            "baseline",
            "rename_name_to_display_name",
            "required_field_removed",
            "pagination_changed",
        ],
    },
    SimServiceMeta {
        service_id: "payment",
        label: "Payment API",
        supported: &[
            "baseline",
            "data_type_changed",
            "default_value_changed",
            "rate_limited429",
            "semantic_meaning_changed",
        ],
    },
    SimServiceMeta {
        service_id: "inventory",
        label: "Inventory API",
        supported: &[
            "baseline",
            "default_value_changed",
            "pagination_changed",
            "service_unavailable503",
        ],
    },
];

fn sim_target_url<'a>(targets: &'a SimTargets, service_id: &str) -> Option<&'a str> {
    match service_id {
        "customer" => Some(&targets.customer_url),
        "payment" => Some(&targets.payment_url),
        "inventory" => Some(&targets.inventory_url),
        _ => None,
    }
}

fn validate_loopback_sim_url(raw: &str) -> Result<reqwest::Url, Response> {
    let parsed = validate_outbound_url(raw, true).map_err(map_arx_err)?;
    let is_loopback = matches!(
        parsed.host_str(),
        Some("127.0.0.1") | Some("localhost") | Some("::1")
    );
    if !is_loopback {
        return Err(api_err(
            StatusCode::FORBIDDEN,
            "simulator control is restricted to loopback addresses",
        ));
    }
    Ok(parsed)
}

fn sim_http_client() -> Result<reqwest::Client, Response> {
    reqwest::Client::builder()
        .timeout(Duration::from_millis(1500))
        .connect_timeout(Duration::from_millis(800))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| api_err(StatusCode::INTERNAL_SERVER_ERROR, e))
}

#[derive(Deserialize)]
struct SimScenarioBody {
    service_id: String,
    scenario: String,
}

#[derive(Deserialize)]
struct SimResetBody {
    service_id: String,
}

async fn sim_services_handler(State(st): State<ApiState>) -> Response {
    let client = match sim_http_client() {
        Ok(c) => c,
        Err(resp) => return resp,
    };

    let mut out = Vec::with_capacity(SIM_SERVICES.len());
    for meta in SIM_SERVICES {
        let base_url = sim_target_url(&st.sim_targets, meta.service_id).unwrap_or_default();
        let health_url = format!("{}/healthz", base_url.trim_end_matches('/'));
        let mut reachable = false;
        let mut active_scenario: Option<Value> = None;
        let mut err_msg: Option<String> = None;

        if validate_loopback_sim_url(&health_url).is_ok() {
            match client.get(&health_url).send().await {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(json_body) = resp.json::<Value>().await {
                        reachable = true;
                        active_scenario = json_body.get("scenario").cloned();
                    } else {
                        err_msg = Some("invalid simulator health payload".to_string());
                    }
                }
                Ok(resp) => {
                    err_msg = Some(format!("simulator health HTTP {}", resp.status().as_u16()));
                }
                Err(e) => {
                    err_msg = Some(format!("simulator unreachable: {e}"));
                }
            }
        } else {
            err_msg = Some("simulator URL rejected by loopback policy".to_string());
        }

        out.push(json!({
            "service_id": meta.service_id,
            "label": meta.label,
            "base_url": base_url,
            "reachable": reachable,
            "active_scenario": active_scenario,
            "supported_scenarios": meta.supported,
            "error": err_msg,
        }));
    }

    (StatusCode::OK, Json(out)).into_response()
}

async fn apply_sim_scenario_for_service(
    st: &ApiState,
    client: &reqwest::Client,
    service_id: &str,
    scenario: SimScenario,
    audit_action: &str,
) -> Result<Value, Response> {
    let base_url = sim_target_url(&st.sim_targets, service_id).ok_or_else(|| {
        api_err(
            StatusCode::BAD_REQUEST,
            format!("unknown simulator service '{service_id}'"),
        )
    })?;
    let control_url = format!("{}/_sim/scenario", base_url.trim_end_matches('/'));
    validate_loopback_sim_url(&control_url)?;

    let resp = client
        .post(&control_url)
        .json(&json!({ "scenario": scenario }))
        .send()
        .await
        .map_err(|e| {
            api_err(
                StatusCode::SERVICE_UNAVAILABLE,
                format!("simulator service '{service_id}' unavailable: {e}"),
            )
        })?;

    if !resp.status().is_success() {
        return Err(api_err(
            StatusCode::BAD_GATEWAY,
            format!(
                "simulator service '{service_id}' returned HTTP {}",
                resp.status().as_u16()
            ),
        ));
    }
    let body: Value = resp.json().await.map_err(|_| {
        api_err(
            StatusCode::BAD_GATEWAY,
            format!("simulator service '{service_id}' returned invalid JSON"),
        )
    })?;

    st.audit
        .append(AuditEntryInput {
            actor: "arx-console".to_string(),
            action: audit_action.to_string(),
            resource_id: service_id.to_string(),
            payload: json!({ "scenario": scenario }),
        })
        .map_err(map_arx_err)?;

    Ok(body)
}

async fn sim_set_scenario_handler(
    State(st): State<ApiState>,
    Json(body): Json<SimScenarioBody>,
) -> Response {
    let service_id = body.service_id.trim().to_ascii_lowercase();
    let Some(meta) = SIM_SERVICES.iter().find(|m| m.service_id == service_id) else {
        return api_err(
            StatusCode::BAD_REQUEST,
            format!("unknown simulator service '{}'", body.service_id.trim()),
        );
    };
    let scenario = match SimScenario::from_name(body.scenario.trim()) {
        Ok(s) => s,
        Err(e) => return map_arx_err(e),
    };
    let canonical_name = serde_json::to_value(scenario)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    if !meta.supported.contains(&canonical_name.as_str()) {
        return api_err(
            StatusCode::BAD_REQUEST,
            format!(
                "scenario '{}' is not supported by service '{}'",
                canonical_name, meta.service_id
            ),
        );
    }

    let client = match sim_http_client() {
        Ok(c) => c,
        Err(resp) => return resp,
    };
    match apply_sim_scenario_for_service(
        &st,
        &client,
        meta.service_id,
        scenario,
        "SIMULATOR_SCENARIO_CHANGED",
    )
    .await
    {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(resp) => resp,
    }
}

async fn sim_reset_handler(State(st): State<ApiState>, Json(body): Json<SimResetBody>) -> Response {
    let target = body.service_id.trim().to_ascii_lowercase();
    let targets: Vec<&str> = if target == "all" {
        SIM_SERVICES.iter().map(|m| m.service_id).collect()
    } else if SIM_SERVICES.iter().any(|m| m.service_id == target) {
        vec![target.as_str()]
    } else {
        return api_err(
            StatusCode::BAD_REQUEST,
            format!("unknown simulator service '{}'", body.service_id.trim()),
        );
    };

    let client = match sim_http_client() {
        Ok(c) => c,
        Err(resp) => return resp,
    };
    let mut updated = Vec::new();
    for svc in targets {
        match apply_sim_scenario_for_service(
            &st,
            &client,
            svc,
            SimScenario::Baseline,
            "SIMULATOR_SCENARIO_RESET",
        )
        .await
        {
            Ok(res) => updated.push(res),
            Err(resp) => return resp,
        }
    }
    (StatusCode::OK, Json(json!({ "reset": updated }))).into_response()
}

fn api_err(status: StatusCode, err: impl std::fmt::Display) -> Response {
    (status, Json(json!({ "error": err.to_string() }))).into_response()
}

fn validate_actor(raw: &str) -> Result<String, Response> {
    const MAX_ACTOR_LEN: usize = 64;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "actor must not be empty or whitespace",
        ));
    }
    if trimmed.len() > MAX_ACTOR_LEN {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            format!("actor exceeds maximum length of {MAX_ACTOR_LEN} characters"),
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "actor must not contain control characters",
        ));
    }
    Ok(trimmed.to_string())
}

fn map_arx_err(err: ArxError) -> Response {
    let status = match err {
        ArxError::NotFound(_) => StatusCode::NOT_FOUND,
        ArxError::Validation(_) | ArxError::AdapterRejected(_) | ArxError::PayloadTooLarge(_) => {
            StatusCode::BAD_REQUEST
        }
        ArxError::SsrfBlocked(_) => StatusCode::FORBIDDEN,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    api_err(status, err)
}

#[derive(Deserialize)]
struct EndpointQuery {
    endpoint_id: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct EndpointBody {
    endpoint_id: String,
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct RegressBody {
    schema: Value,
}

#[derive(Deserialize)]
struct ActorBody {
    actor: String,
    note: Option<String>,
}

#[derive(Deserialize)]
struct RollbackBody {
    endpoint_id: String,
    actor: String,
    note: Option<String>,
}

#[derive(Deserialize)]
struct ApplyBody {
    endpoint_id: String,
    payload: Value,
}

#[derive(Deserialize)]
struct ReproduceBody {
    run_id: String,
}

async fn overview_handler(State(st): State<ApiState>) -> Response {
    let endpoints = match st.store.list_endpoints() {
        Ok(v) => v,
        Err(e) => return map_arx_err(e),
    };
    let nodes = st.store.list_dependency_nodes().unwrap_or_default();
    let edges = st.store.list_dependency_edges().unwrap_or_default();
    let runs = st.store.list_impact_runs(None, 50).unwrap_or_default();
    let adapters = st
        .store
        .list_adapter_proposals(None, 50)
        .unwrap_or_default();
    let active_adapters = adapters
        .iter()
        .filter(|a| a.lifecycle_state == AdapterLifecycleState::Active)
        .count();
    let chain_seq = st.audit.verify_chain().ok();
    let pending_outbox = st.store.pending_audit_outbox_count().unwrap_or(0);
    let dead_letter = st
        .store
        .list_audit_outbox(Some("DEAD_LETTER"))
        .map(|v| v.len())
        .unwrap_or(0);

    (
        StatusCode::OK,
        Json(json!({
            "endpoints_count": endpoints.len(),
            "dependency_nodes_count": nodes.len(),
            "dependency_edges_count": edges.len(),
            "impact_runs_count": runs.len(),
            "adapters_count": adapters.len(),
            "active_adapters_count": active_adapters,
            "audit_chain_verified": chain_seq.is_some(),
            "audit_chain_seq": chain_seq,
            "pending_outbox_count": pending_outbox,
            "dead_letter_count": dead_letter,
            "allow_insecure_http_local": st.cfg.allow_insecure_http_local,
        })),
    )
        .into_response()
}

#[derive(Deserialize)]
struct RegisterEndpointBody {
    endpoint_id: String,
    service_name: String,
    method: String,
    path_template: String,
    base_url: String,
    auth_profile: Option<String>,
    tags: Option<BTreeMap<String, String>>,
}

fn validate_identifier(field: &str, raw: &str) -> Result<String, Response> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            format!("{field} must be 1..=64 characters"),
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            format!("{field} may only contain ASCII alphanumeric characters, '-', '_', or '.'"),
        ));
    }
    Ok(trimmed.to_string())
}

async fn endpoints_handler(State(st): State<ApiState>) -> Response {
    match st.store.list_endpoints() {
        Ok(eps) => (StatusCode::OK, Json(eps)).into_response(),
        Err(e) => map_arx_err(e),
    }
}

async fn register_endpoint_handler(
    State(st): State<ApiState>,
    Json(body): Json<RegisterEndpointBody>,
) -> Response {
    let endpoint_id = match validate_identifier("endpoint_id", &body.endpoint_id) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let service_name = match validate_identifier("service_name", &body.service_name) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let method: HttpMethod =
        match serde_json::from_str(&format!("\"{}\"", body.method.trim().to_ascii_uppercase())) {
            Ok(m) => m,
            Err(_) => {
                return api_err(
                    StatusCode::BAD_REQUEST,
                    format!("unsupported HTTP method '{}'", body.method.trim()),
                )
            }
        };
    let path_template = body.path_template.trim().to_string();
    if path_template.is_empty()
        || !path_template.starts_with('/')
        || path_template.len() > 256
        || path_template
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return api_err(
            StatusCode::BAD_REQUEST,
            "path_template must start with '/', be 1..=256 chars, and contain no whitespace",
        );
    }

    let base_url = body.base_url.trim().trim_end_matches('/').to_string();
    let full_target = format!("{base_url}{path_template}");
    if let Err(e) = validate_outbound_url(&full_target, st.cfg.allow_insecure_http_local) {
        return map_arx_err(e);
    }

    let ep_id = EndpointId(endpoint_id.clone());
    match st.store.get_endpoint(&ep_id) {
        Ok(Some(_)) => {
            return api_err(
                StatusCode::CONFLICT,
                format!("endpoint '{endpoint_id}' already exists"),
            );
        }
        Ok(None) => {}
        Err(e) => return map_arx_err(e),
    }

    let ep = ApiEndpoint {
        endpoint_id: ep_id,
        service_name: service_name.clone(),
        method,
        path_template: path_template.clone(),
        base_url: base_url.clone(),
        auth_profile: body
            .auth_profile
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        tags: body.tags.unwrap_or_default(),
    };
    let now_ms = SystemClock.now_utc_ms();
    if let Err(e) = st.store.upsert_endpoint(&ep, now_ms) {
        return map_arx_err(e);
    }
    if let Err(e) = st.audit.append(AuditEntryInput {
        actor: "arx-console".to_string(),
        action: "ENDPOINT_REGISTERED".to_string(),
        resource_id: endpoint_id,
        payload: json!({
            "service_name": service_name,
            "method": method,
            "path_template": path_template,
            "base_url": base_url,
        }),
    }) {
        return map_arx_err(e);
    }

    (StatusCode::CREATED, Json(ep)).into_response()
}

async fn observe_handler(State(st): State<ApiState>, Json(body): Json<EndpointBody>) -> Response {
    let ep_id = EndpointId(body.endpoint_id);
    let ep = match st.store.get_endpoint(&ep_id) {
        Ok(Some(e)) => e,
        Ok(None) => return api_err(StatusCode::NOT_FOUND, "endpoint not found"),
        Err(e) => return map_arx_err(e),
    };
    let transport = match BoundedHttpClient::from_config(&st.cfg) {
        Ok(t) => Arc::new(t),
        Err(e) => return map_arx_err(e),
    };
    let observer = ApiObserver::new(
        transport,
        Arc::clone(&st.store),
        Arc::clone(&st.audit),
        Arc::new(SystemClock),
        st.cfg.json_max_depth,
    );
    match observer
        .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
        .await
    {
        Ok(obs) => (StatusCode::OK, Json(obs)).into_response(),
        Err(e) => map_arx_err(e),
    }
}

async fn observations_handler(
    State(st): State<ApiState>,
    Query(q): Query<EndpointQuery>,
) -> Response {
    let ep = q.endpoint_id.map(EndpointId);
    let limit = q.limit.unwrap_or(20).min(100);
    match st.store.list_observations(ep.as_ref(), limit) {
        Ok(obs) => (StatusCode::OK, Json(obs)).into_response(),
        Err(e) => map_arx_err(e),
    }
}

async fn fingerprint_handler(
    State(st): State<ApiState>,
    Json(body): Json<EndpointBody>,
) -> Response {
    let ep = EndpointId(body.endpoint_id);
    let limit = body.limit.unwrap_or(5).min(100);
    let obs = match st.store.list_observations(Some(&ep), limit) {
        Ok(o) => o,
        Err(e) => return map_arx_err(e),
    };
    let now_ms = SystemClock.now_utc_ms();
    let fp = match FingerprintBuilder::from_observations(&ep, &obs, now_ms) {
        Ok(f) => f,
        Err(e) => return map_arx_err(e),
    };
    if let Err(e) = st.store.save_fingerprint(&fp) {
        return map_arx_err(e);
    }
    (StatusCode::OK, Json(fp)).into_response()
}

async fn diff_handler(State(st): State<ApiState>, Query(q): Query<EndpointQuery>) -> Response {
    let Some(ep_str) = q.endpoint_id else {
        return api_err(StatusCode::BAD_REQUEST, "endpoint_id is required");
    };
    let ep = EndpointId(ep_str);
    let limit = q.limit.unwrap_or(1).min(100);
    let baseline = match st.store.latest_fingerprint(&ep) {
        Ok(Some(b)) => b,
        Ok(None) => return api_err(StatusCode::NOT_FOUND, "no baseline fingerprint"),
        Err(e) => return map_arx_err(e),
    };
    let obs = match st.store.list_observations(Some(&ep), limit) {
        Ok(o) => o,
        Err(e) => return map_arx_err(e),
    };
    let now_ms = SystemClock.now_utc_ms();
    let candidate = match FingerprintBuilder::from_observations(&ep, &obs, now_ms) {
        Ok(c) => c,
        Err(e) => return map_arx_err(e),
    };
    let report = BehaviouralDriftEngine::analyze_fingerprints(&baseline, &candidate, &[], now_ms);
    (StatusCode::OK, Json(report)).into_response()
}

async fn dependencies_handler(State(st): State<ApiState>) -> Response {
    let nodes = match st.store.list_dependency_nodes() {
        Ok(n) => n,
        Err(e) => return map_arx_err(e),
    };
    let edges = match st.store.list_dependency_edges() {
        Ok(e) => e,
        Err(e) => return map_arx_err(e),
    };
    (
        StatusCode::OK,
        Json(json!({ "nodes": nodes, "edges": edges })),
    )
        .into_response()
}

#[derive(Deserialize)]
struct RegisterDependencyNodeBody {
    node_id: String,
    kind: String,
    name: String,
    criticality: Option<String>,
    endpoint_id: Option<String>,
}

#[derive(Deserialize)]
struct RegisterDependencyEdgeBody {
    edge_id: String,
    from_node_id: String,
    to_node_id: String,
    relation: String,
    field_pointer: Option<String>,
    access_mode: Option<AccessMode>,
    evidence_kind: Option<String>,
    evidence_ref: Option<String>,
    confidence: Option<f64>,
    note: Option<String>,
}

fn validate_rfc6901_pointer(ptr: &str) -> Result<(), Response> {
    if ptr.is_empty() || !ptr.starts_with('/') || ptr.len() > 256 {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "field_pointer must start with '/' and be 1..=256 characters",
        ));
    }
    if ptr.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(api_err(
            StatusCode::BAD_REQUEST,
            "field_pointer must not contain whitespace or control characters",
        ));
    }
    for seg in ptr[1..].split('/') {
        let mut chars = seg.chars();
        while let Some(c) = chars.next() {
            if c == '~' && !matches!(chars.next(), Some('0' | '1')) {
                return Err(api_err(
                    StatusCode::BAD_REQUEST,
                    "field_pointer contains invalid '~' escape (only ~0 and ~1 allowed)",
                ));
            }
        }
    }
    Ok(())
}

async fn register_dependency_node_handler(
    State(st): State<ApiState>,
    Json(body): Json<RegisterDependencyNodeBody>,
) -> Response {
    let node_id = match validate_identifier("node_id", &body.node_id) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let name = body.name.trim().to_string();
    if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
        return api_err(
            StatusCode::BAD_REQUEST,
            "name must be 1..=128 characters with no control characters",
        );
    }
    let Ok(kind) = serde_json::from_str::<DependencyEntityKind>(&format!(
        "\"{}\"",
        body.kind.trim().to_ascii_uppercase()
    )) else {
        return api_err(
            StatusCode::BAD_REQUEST,
            format!("invalid dependency entity kind '{}'", body.kind.trim()),
        );
    };
    let crit_raw = body.criticality.as_deref().unwrap_or("P1").trim();
    let Ok(criticality) =
        serde_json::from_str::<CriticalityTier>(&format!("\"{}\"", crit_raw.to_ascii_uppercase()))
    else {
        return api_err(
            StatusCode::BAD_REQUEST,
            format!("invalid criticality tier '{crit_raw}' (expected P0..P3)"),
        );
    };

    let endpoint_id = match body
        .endpoint_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(ep_str) => {
            let valid_ep = match validate_identifier("endpoint_id", ep_str) {
                Ok(v) => v,
                Err(resp) => return resp,
            };
            let ep = EndpointId(valid_ep);
            match st.store.get_endpoint(&ep) {
                Ok(Some(_)) => Some(ep),
                Ok(None) => {
                    return api_err(
                        StatusCode::NOT_FOUND,
                        format!("referenced endpoint '{}' not found", ep.0),
                    );
                }
                Err(e) => return map_arx_err(e),
            }
        }
        None => None,
    };

    match st.store.get_dependency_node(&node_id) {
        Ok(Some(_)) => {
            return api_err(
                StatusCode::CONFLICT,
                format!("dependency node '{node_id}' already exists"),
            );
        }
        Ok(None) => {}
        Err(e) => return map_arx_err(e),
    }

    let now_ms = SystemClock.now_utc_ms();
    let node = DependencyNode {
        node_id: node_id.clone(),
        kind,
        name,
        criticality,
        endpoint_id,
        metadata: BTreeMap::new(),
        created_at_ms: now_ms,
    };
    let audit_input = AuditEntryInput {
        actor: "arx-console".to_string(),
        action: "DEPENDENCY_NODE_REGISTERED".to_string(),
        resource_id: node_id,
        payload: json!({ "kind": kind, "criticality": criticality }),
    };
    if let Err(e) = st
        .store
        .upsert_dependency_node_audited(&node, &audit_input, now_ms)
    {
        return map_arx_err(e);
    }
    if let Err(e) = st.store.flush_audit_outbox(st.audit.as_ref(), now_ms) {
        return map_arx_err(e);
    }

    (StatusCode::CREATED, Json(node)).into_response()
}

async fn register_dependency_edge_handler(
    State(st): State<ApiState>,
    Json(body): Json<RegisterDependencyEdgeBody>,
) -> Response {
    let edge_id = match validate_identifier("edge_id", &body.edge_id) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let from_node_id = match validate_identifier("from_node_id", &body.from_node_id) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let to_node_id = match validate_identifier("to_node_id", &body.to_node_id) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    if from_node_id == to_node_id {
        return api_err(
            StatusCode::BAD_REQUEST,
            format!("self-loop edge forbidden on '{from_node_id}'"),
        );
    }

    let Ok(relation) = serde_json::from_str::<DependencyRelation>(&format!(
        "\"{}\"",
        body.relation.trim().to_ascii_uppercase()
    )) else {
        return api_err(
            StatusCode::BAD_REQUEST,
            format!("invalid dependency relation '{}'", body.relation.trim()),
        );
    };
    let ev_raw = body
        .evidence_kind
        .as_deref()
        .unwrap_or("EXPLICIT_REGISTRATION")
        .trim();
    let Ok(evidence_kind) = serde_json::from_str::<DependencyEvidenceKind>(&format!(
        "\"{}\"",
        ev_raw.to_ascii_uppercase()
    )) else {
        return api_err(
            StatusCode::BAD_REQUEST,
            format!("invalid evidence_kind '{ev_raw}'"),
        );
    };

    let field_pointer = match body
        .field_pointer
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(ptr) => {
            if let Err(resp) = validate_rfc6901_pointer(ptr) {
                return resp;
            }
            Some(ptr.to_string())
        }
        None => None,
    };

    let confidence = body.confidence.unwrap_or(1.0);
    if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
        return api_err(
            StatusCode::BAD_REQUEST,
            "confidence must be a finite number in [0.0, 1.0]",
        );
    }

    match st.store.get_dependency_node(&from_node_id) {
        Ok(Some(_)) => {}
        Ok(None) => {
            return api_err(
                StatusCode::NOT_FOUND,
                format!("from_node_id '{from_node_id}' not found"),
            );
        }
        Err(e) => return map_arx_err(e),
    }
    match st.store.get_dependency_node(&to_node_id) {
        Ok(Some(_)) => {}
        Ok(None) => {
            return api_err(
                StatusCode::NOT_FOUND,
                format!("to_node_id '{to_node_id}' not found"),
            );
        }
        Err(e) => return map_arx_err(e),
    }

    let existing_edges = match st.store.list_dependency_edges() {
        Ok(e) => e,
        Err(e) => return map_arx_err(e),
    };
    if existing_edges.iter().any(|e| e.edge_id == edge_id) {
        return api_err(
            StatusCode::CONFLICT,
            format!("dependency edge '{edge_id}' already exists"),
        );
    }

    let now_ms = SystemClock.now_utc_ms();
    let edge = DependencyEdge {
        edge_id: edge_id.clone(),
        from_node_id,
        to_node_id,
        relation,
        field_pointer,
        access_mode: Some(body.access_mode.unwrap_or(AccessMode::ReadRequired)),
        evidence_kind,
        evidence_ref: body
            .evidence_ref
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        confidence,
        first_observed_ms: now_ms,
        last_observed_ms: now_ms,
        note: body
            .note
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
    };
    let audit_input = AuditEntryInput {
        actor: "arx-console".to_string(),
        action: "DEPENDENCY_EDGE_REGISTERED".to_string(),
        resource_id: edge_id,
        payload: json!({ "relation": relation, "confidence": confidence }),
    };
    if let Err(e) = st
        .store
        .upsert_dependency_edge_audited(&edge, &audit_input, now_ms)
    {
        return map_arx_err(e);
    }
    if let Err(e) = st.store.flush_audit_outbox(st.audit.as_ref(), now_ms) {
        return map_arx_err(e);
    }

    (StatusCode::CREATED, Json(edge)).into_response()
}

async fn impact_analyze_handler(
    State(st): State<ApiState>,
    Json(body): Json<EndpointBody>,
) -> Response {
    let ep = EndpointId(body.endpoint_id.clone());
    let limit = body.limit.unwrap_or(1).min(100);
    let baseline = match st.store.latest_fingerprint(&ep) {
        Ok(Some(b)) => b,
        Ok(None) => return api_err(StatusCode::NOT_FOUND, "no baseline fingerprint"),
        Err(e) => return map_arx_err(e),
    };
    let obs = match st.store.list_observations(Some(&ep), limit) {
        Ok(o) => o,
        Err(e) => return map_arx_err(e),
    };
    let now_ms = SystemClock.now_utc_ms();
    let candidate = match FingerprintBuilder::from_observations(&ep, &obs, now_ms) {
        Ok(c) => c,
        Err(e) => return map_arx_err(e),
    };
    let report = BehaviouralDriftEngine::analyze_fingerprints(&baseline, &candidate, &[], now_ms);
    let nodes = match st.store.list_dependency_nodes() {
        Ok(n) => n,
        Err(e) => return map_arx_err(e),
    };
    let edges = match st.store.list_dependency_edges() {
        Ok(e) => e,
        Err(e) => return map_arx_err(e),
    };
    let verified_active = st.store.verify_active_adapter_ready(&ep).ok();
    let run =
        ImpactAnalysisEngine::analyze(&report, &nodes, &edges, verified_active.as_ref(), now_ms);
    let snapshot = match ImpactAnalysisEngine::build_snapshot(
        &run.run_id,
        &report,
        &nodes,
        &edges,
        verified_active.as_ref(),
    ) {
        Ok(s) => s,
        Err(e) => return map_arx_err(e),
    };
    let audit_input = AuditEntryInput {
        actor: "arx-console".to_string(),
        action: "IMPACT_ANALYSIS_RUN".to_string(),
        resource_id: run.run_id.clone(),
        payload: json!({
            "endpoint_id": body.endpoint_id,
            "overall_impact_score": run.overall_impact_score,
            "overall_tier": run.overall_tier,
            "blast_radius_count": run.blast_radius_count,
            "snapshot_sha256": snapshot.snapshot_sha256,
        }),
    };
    if let Err(e) =
        st.store
            .save_impact_run_with_snapshot_audited(&run, &snapshot, &audit_input, now_ms)
    {
        return map_arx_err(e);
    }
    if let Err(e) = st.store.flush_audit_outbox(st.audit.as_ref(), now_ms) {
        return map_arx_err(e);
    }
    (StatusCode::OK, Json(run)).into_response()
}

async fn impact_history_handler(
    State(st): State<ApiState>,
    Query(q): Query<EndpointQuery>,
) -> Response {
    let ep = q.endpoint_id.map(EndpointId);
    let limit = q.limit.unwrap_or(20).min(100);
    match st.store.list_impact_runs(ep.as_ref(), limit) {
        Ok(runs) => (StatusCode::OK, Json(runs)).into_response(),
        Err(e) => map_arx_err(e),
    }
}

async fn impact_reproduce_handler(
    State(st): State<ApiState>,
    Json(body): Json<ReproduceBody>,
) -> Response {
    let snap = match st.store.get_impact_run_snapshot(&body.run_id) {
        Ok(Some(s)) => s,
        Ok(None) => return api_err(StatusCode::NOT_FOUND, "impact snapshot not found"),
        Err(e) => return map_arx_err(e),
    };
    let now_ms = SystemClock.now_utc_ms();
    match ImpactAnalysisEngine::reproduce_from_snapshot(&snap, now_ms) {
        Ok(run) => (StatusCode::OK, Json(run)).into_response(),
        Err(e) => map_arx_err(e),
    }
}

async fn adapters_handler(State(st): State<ApiState>, Query(q): Query<EndpointQuery>) -> Response {
    let ep = q.endpoint_id.map(EndpointId);
    let limit = q.limit.unwrap_or(50).min(200);
    let proposals = match st.store.list_adapter_proposals(ep.as_ref(), limit) {
        Ok(p) => p,
        Err(e) => return map_arx_err(e),
    };
    let mut enriched = Vec::with_capacity(proposals.len());
    for p in proposals {
        let regressions = st
            .store
            .list_regression_reports(&p.spec.adapter_id)
            .unwrap_or_default();
        enriched.push(json!({
            "proposal": p,
            "regressions": regressions,
        }));
    }
    (StatusCode::OK, Json(enriched)).into_response()
}

async fn adapter_propose_handler(
    State(st): State<ApiState>,
    Json(body): Json<EndpointBody>,
) -> Response {
    let ep = EndpointId(body.endpoint_id.clone());
    let limit = body.limit.unwrap_or(1).min(100);
    let baseline = match st.store.latest_fingerprint(&ep) {
        Ok(Some(b)) => b,
        Ok(None) => return api_err(StatusCode::NOT_FOUND, "no baseline fingerprint"),
        Err(e) => return map_arx_err(e),
    };
    let obs = match st.store.list_observations(Some(&ep), limit) {
        Ok(o) => o,
        Err(e) => return map_arx_err(e),
    };
    let now_ms = SystemClock.now_utc_ms();
    let candidate = match FingerprintBuilder::from_observations(&ep, &obs, now_ms) {
        Ok(c) => c,
        Err(e) => return map_arx_err(e),
    };
    let report = BehaviouralDriftEngine::analyze_fingerprints(&baseline, &candidate, &[], now_ms);
    let next_ver = st.store.next_adapter_version(&ep).unwrap_or(1);
    let proposal = match AdapterSynthesizer::synthesize(&report, &baseline, next_ver, now_ms) {
        Ok(p) => p,
        Err(e) => return map_arx_err(e),
    };
    if let Err(e) = st
        .store
        .save_adapter_proposal(&proposal, "arx-console", None, now_ms)
    {
        return map_arx_err(e);
    }
    if let Err(e) = st.audit.append(AuditEntryInput {
        actor: "arx-console".to_string(),
        action: "ADAPTER_PROPOSED".to_string(),
        resource_id: proposal.spec.adapter_id.0.clone(),
        payload: json!({
            "endpoint_id": body.endpoint_id,
            "version": proposal.version,
            "safety_class": proposal.safety_class,
            "artifact_sha256": proposal.spec.artifact_sha256,
        }),
    }) {
        return map_arx_err(e);
    }
    (StatusCode::OK, Json(proposal)).into_response()
}

async fn adapter_validate_handler(
    State(st): State<ApiState>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    let adp_id = AdapterId(id);
    let prop = match st.store.get_adapter_proposal(&adp_id) {
        Ok(Some(p)) => p,
        Ok(None) => return api_err(StatusCode::NOT_FOUND, "adapter proposal not found"),
        Err(e) => return map_arx_err(e),
    };
    let now_ms = SystemClock.now_utc_ms();
    if let Err(e) = st.store.transition_adapter_state(
        &adp_id,
        AdapterLifecycleState::Validating,
        "arx-console",
        None,
        now_ms,
    ) {
        return map_arx_err(e);
    }
    let recomputed = match compute_ops_sha256(&prop.spec.transform_ops) {
        Ok(h) => h,
        Err(e) => return map_arx_err(e),
    };
    if recomputed != prop.spec.artifact_sha256 {
        return api_err(StatusCode::BAD_REQUEST, "artifact SHA-256 mismatch");
    }
    if let Err(e) = validate_adapter_spec(&prop.spec, SandboxLimits::default()) {
        let _ = st.store.transition_adapter_state(
            &adp_id,
            AdapterLifecycleState::Rejected,
            "arx-console",
            Some(&e.to_string()),
            now_ms,
        );
        return map_arx_err(e);
    }
    let updated = match st.store.transition_adapter_state(
        &adp_id,
        AdapterLifecycleState::Validated,
        "arx-console",
        Some("AST validated"),
        now_ms,
    ) {
        Ok(u) => u,
        Err(e) => return map_arx_err(e),
    };
    if let Err(e) = st.audit.append(AuditEntryInput {
        actor: "arx-console".to_string(),
        action: "ADAPTER_VALIDATED".to_string(),
        resource_id: adp_id.0,
        payload: json!({ "artifact_sha256": updated.spec.artifact_sha256 }),
    }) {
        return map_arx_err(e);
    }
    (StatusCode::OK, Json(updated)).into_response()
}

async fn adapter_regress_handler(
    State(st): State<ApiState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<RegressBody>,
) -> Response {
    let adp_id = AdapterId(id);
    let prop = match st.store.get_adapter_proposal(&adp_id) {
        Ok(Some(p)) => p,
        Ok(None) => return api_err(StatusCode::NOT_FOUND, "adapter proposal not found"),
        Err(e) => return map_arx_err(e),
    };
    let obs = match st.store.list_observations(Some(&prop.spec.endpoint_id), 20) {
        Ok(o) => o,
        Err(e) => return map_arx_err(e),
    };
    let mut base_bodies = Vec::new();
    let mut drifted_bodies = Vec::new();
    for o in &obs {
        if let Some(ref b) = o.body_json {
            if drifted_bodies.is_empty() {
                drifted_bodies.push(b.clone());
            } else {
                base_bodies.push(b.clone());
            }
        }
    }
    if base_bodies.is_empty() {
        base_bodies = drifted_bodies.clone();
    }
    if drifted_bodies.is_empty() {
        return api_err(
            StatusCode::BAD_REQUEST,
            "no observed JSON responses available for regression",
        );
    }
    let now_ms = SystemClock.now_utc_ms();
    let report = RegressionEngine::run(&prop, &body.schema, &base_bodies, &drifted_bodies, now_ms);
    if let Err(e) = st.store.save_regression_report(&report) {
        return map_arx_err(e);
    }
    if let Err(e) = st.audit.append(AuditEntryInput {
        actor: "arx-console".to_string(),
        action: "ADAPTER_REGRESSED".to_string(),
        resource_id: adp_id.0,
        payload: json!({
            "passed": report.passed,
            "passed_cases": report.passed_cases,
            "failed_cases": report.failed_cases,
        }),
    }) {
        return map_arx_err(e);
    }
    (StatusCode::OK, Json(report)).into_response()
}

async fn adapter_approve_handler(
    State(st): State<ApiState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<ActorBody>,
) -> Response {
    let actor = match validate_actor(&body.actor) {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    let adp_id = AdapterId(id);
    let now_ms = SystemClock.now_utc_ms();
    let updated = match st.store.transition_adapter_state(
        &adp_id,
        AdapterLifecycleState::Approved,
        &actor,
        body.note.as_deref(),
        now_ms,
    ) {
        Ok(u) => u,
        Err(e) => return map_arx_err(e),
    };
    if let Err(e) = st.audit.append(AuditEntryInput {
        actor,
        action: "ADAPTER_APPROVED".to_string(),
        resource_id: adp_id.0,
        payload: json!({ "version": updated.version }),
    }) {
        return map_arx_err(e);
    }
    (StatusCode::OK, Json(updated)).into_response()
}

async fn adapter_reject_handler(
    State(st): State<ApiState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<ActorBody>,
) -> Response {
    let actor = match validate_actor(&body.actor) {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    let adp_id = AdapterId(id);
    let now_ms = SystemClock.now_utc_ms();
    let updated = match st.store.transition_adapter_state(
        &adp_id,
        AdapterLifecycleState::Rejected,
        &actor,
        body.note.as_deref(),
        now_ms,
    ) {
        Ok(u) => u,
        Err(e) => return map_arx_err(e),
    };
    if let Err(e) = st.audit.append(AuditEntryInput {
        actor,
        action: "ADAPTER_REJECTED".to_string(),
        resource_id: adp_id.0,
        payload: json!({ "version": updated.version }),
    }) {
        return map_arx_err(e);
    }
    (StatusCode::OK, Json(updated)).into_response()
}

async fn adapter_activate_handler(
    State(st): State<ApiState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<ActorBody>,
) -> Response {
    let actor = match validate_actor(&body.actor) {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    let adp_id = AdapterId(id);
    let now_ms = SystemClock.now_utc_ms();
    let updated = match st.store.transition_adapter_state(
        &adp_id,
        AdapterLifecycleState::Active,
        &actor,
        body.note.as_deref(),
        now_ms,
    ) {
        Ok(u) => u,
        Err(e) => return map_arx_err(e),
    };
    if let Err(e) = st.audit.append(AuditEntryInput {
        actor,
        action: "ADAPTER_ACTIVATED".to_string(),
        resource_id: adp_id.0,
        payload: json!({ "version": updated.version }),
    }) {
        return map_arx_err(e);
    }
    (StatusCode::OK, Json(updated)).into_response()
}

async fn adapter_rollback_handler(
    State(st): State<ApiState>,
    Json(body): Json<RollbackBody>,
) -> Response {
    let actor = match validate_actor(&body.actor) {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    let ep = EndpointId(body.endpoint_id.clone());
    let now_ms = SystemClock.now_utc_ms();
    let (rolled_back_id, restored_id) = match st.store.rollback_active_adapter(
        &ep,
        &actor,
        body.note.as_deref().unwrap_or("operator rollback"),
        now_ms,
    ) {
        Ok(r) => r,
        Err(e) => return map_arx_err(e),
    };
    if let Err(e) = st.audit.append(AuditEntryInput {
        actor,
        action: "ADAPTER_ROLLED_BACK".to_string(),
        resource_id: rolled_back_id.0.clone(),
        payload: json!({
            "endpoint_id": body.endpoint_id,
            "rolled_back_adapter_id": rolled_back_id,
            "restored_adapter_id": restored_id,
        }),
    }) {
        return map_arx_err(e);
    }
    (
        StatusCode::OK,
        Json(json!({
            "rolled_back_adapter_id": rolled_back_id,
            "restored_adapter_id": restored_id,
        })),
    )
        .into_response()
}

async fn adapter_apply_handler(
    State(st): State<ApiState>,
    Json(body): Json<ApplyBody>,
) -> Response {
    let ep = EndpointId(body.endpoint_id);
    let proposal = match st.store.verify_active_adapter_ready(&ep) {
        Ok(p) => p,
        Err(e) => return map_arx_err(e),
    };
    if proposal.spec.validation_status != ValidationStatus::Passed {
        return api_err(StatusCode::BAD_REQUEST, "active adapter not validated");
    }
    let interpreter = RestrictedTransformInterpreter;
    let recovered = match interpreter.apply(&proposal.spec, &body.payload, SandboxLimits::default())
    {
        Ok(v) => v,
        Err(e) => return map_arx_err(e),
    };
    (
        StatusCode::OK,
        Json(json!({
            "adapter_id": proposal.spec.adapter_id,
            "version": proposal.version,
            "artifact_sha256": proposal.spec.artifact_sha256,
            "raw": body.payload,
            "recovered": recovered,
        })),
    )
        .into_response()
}

async fn audit_handler(State(st): State<ApiState>, Query(q): Query<EndpointQuery>) -> Response {
    let limit = q.limit.unwrap_or(50).min(200);
    let entries = match st.audit.read_entries(limit) {
        Ok(e) => e,
        Err(e) => return map_arx_err(e),
    };
    let outbox = st.store.list_audit_outbox(None).unwrap_or_default();
    let chain_seq = st.audit.verify_chain().ok();
    (
        StatusCode::OK,
        Json(json!({
            "chain_verified": chain_seq.is_some(),
            "chain_seq": chain_seq,
            "entries": entries,
            "outbox": outbox.into_iter().map(|(id, status, attempts, err)| json!({
                "outbox_id": id,
                "status": status,
                "attempts": attempts,
                "last_error": err,
            })).collect::<Vec<_>>(),
        })),
    )
        .into_response()
}

fn web_dist_dir() -> PathBuf {
    PathBuf::from("web/dist")
}

async fn ui_index_handler() -> Response {
    let index_path = web_dist_dir().join("index.html");
    match std::fs::read_to_string(&index_path) {
        Ok(html) => Html(html).into_response(),
        Err(_) => Html(
            "<!doctype html><html><body style='background:#0C1017;color:#E6EDF3;font-family:monospace;padding:2rem'><h1>APIResilience-X Control Plane</h1><p>API ready at <code>/api/overview</code>. Build <code>web/</code> with <code>npm run build</code> to serve the UI.</p></body></html>",
        )
        .into_response(),
    }
}

async fn ui_asset_handler(AxumPath(file): AxumPath<String>) -> Response {
    if file.contains("..") || file.contains('/') || file.contains('\\') {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let asset_path = web_dist_dir().join("assets").join(&file);
    let Ok(bytes) = std::fs::read(&asset_path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = if file.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if file.ends_with(".css") {
        "text/css; charset=utf-8"
    } else {
        "application/octet-stream"
    };
    ([(header::CONTENT_TYPE, mime)], bytes).into_response()
}
