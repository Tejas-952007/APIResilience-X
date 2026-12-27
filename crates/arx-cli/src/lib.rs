//! CLI wiring, structured logging, simulator services, and Axum health server.

pub mod api;
pub mod simulator;
pub mod tui;

use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use arx_adapter::{compute_ops_sha256, validate_adapter_spec};
use arx_core::{
    AdapterId, AdapterSpec, ArxConfig, ArxError, ArxResult, AuditEntryInput, AuditSink, EndpointId,
    LogFormat, SandboxLimits, SnapshotId, ValidationStatus,
};
use arx_drift::validate_json_against_schema;
use arx_probe::BoundedHttpClient;
use arx_store::{JsonlAuditSink, SqliteStore};

/// Shared application state for the Axum server.
#[derive(Clone)]
pub struct AppState {
    /// SQLite operational store.
    pub store: Arc<SqliteStore>,
    /// Tamper-evident audit sink.
    pub audit: Arc<JsonlAuditSink>,
}

/// Initialize structured `tracing` subscriber (pretty or JSON).
pub fn init_tracing(format: LogFormat) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    match format {
        LogFormat::Pretty => {
            let _ = tracing_subscriber::fmt()
                .with_env_filter(filter)
                .with_target(true)
                .try_init();
        }
        LogFormat::Json => {
            let _ = tracing_subscriber::fmt()
                .json()
                .with_env_filter(filter)
                .with_target(true)
                .try_init();
        }
    }
}

/// Initialize SQLite store, run idempotent migrations, and open audit log.
pub fn bootstrap_storage(cfg: &ArxConfig) -> ArxResult<(Arc<SqliteStore>, Arc<JsonlAuditSink>)> {
    cfg.validate()?;
    let _http_client = BoundedHttpClient::from_config(cfg)?;
    validate_json_against_schema(&json!({"type": "object"}), &json!({}))?;
    let empty_spec = AdapterSpec {
        adapter_id: AdapterId("bootstrap-check".to_string()),
        endpoint_id: EndpointId("bootstrap-check".to_string()),
        from_snapshot_id: SnapshotId("s0".to_string()),
        to_snapshot_id: SnapshotId("s0".to_string()),
        transform_ops: Vec::new(),
        rollback_safe: true,
        validation_status: ValidationStatus::Pending,
        artifact_sha256: compute_ops_sha256(&[])?,
        generated_at_ms: 0,
    };
    validate_adapter_spec(&empty_spec, SandboxLimits::default())?;

    let store = Arc::new(SqliteStore::open(&cfg.db_path)?);
    let applied = store.migrate()?;
    let audit_path = cfg.audit_dir.join("arx-audit.jsonl");
    let audit = Arc::new(JsonlAuditSink::open(&audit_path)?);

    audit.append(AuditEntryInput {
        actor: "arx-cli".to_string(),
        action: "BOOTSTRAP".to_string(),
        resource_id: "system".to_string(),
        payload: json!({
            "migrations_applied": applied,
            "listen_addr": cfg.listen_addr.to_string(),
        }),
    })?;

    Ok((store, audit))
}

/// Build the Axum router with `/healthz`, `/readyz`, and `/api/*` endpoints.
pub fn build_router(state: AppState) -> Router {
    build_router_with_config(state, ArxConfig::default())
}

/// Build the Axum router with explicit [`ArxConfig`] (e.g. `allow_insecure_http_local`).
pub fn build_router_with_config(state: AppState, cfg: ArxConfig) -> Router {
    build_router_with_sim(state, cfg, api::SimTargets::default())
}

/// Build the Axum router with explicit [`ArxConfig`] and [`api::SimTargets`].
pub fn build_router_with_sim(
    state: AppState,
    cfg: ArxConfig,
    sim_targets: api::SimTargets,
) -> Router {
    let api_state = api::ApiState {
        store: Arc::clone(&state.store),
        audit: Arc::clone(&state.audit),
        cfg,
        sim_targets,
    };
    Router::new()
        .route("/healthz", get(healthz_handler))
        .route("/readyz", get(readyz_handler))
        .with_state(state)
        .merge(api::api_router(api_state))
}

async fn healthz_handler() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(json!({
            "status": "ok",
            "service": "apiresilience-x",
            "version": env!("CARGO_PKG_VERSION"),
        })),
    )
}

async fn readyz_handler(State(state): State<AppState>) -> impl IntoResponse {
    match state.store.health_check() {
        Ok(()) => (
            StatusCode::OK,
            Json(json!({
                "status": "ready",
                "sqlite": "ok",
            })),
        ),
        Err(err) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "status": "unavailable",
                "error": err.to_string(),
            })),
        ),
    }
}

/// Start the Axum HTTP server on `addr` and run until `shutdown` resolves.
pub async fn serve_until<F>(addr: SocketAddr, state: AppState, shutdown: F) -> ArxResult<SocketAddr>
where
    F: Future<Output = ()> + Send + 'static,
{
    serve_until_with_config(addr, state, ArxConfig::default(), shutdown).await
}

/// Start the Axum HTTP server with explicit [`ArxConfig`] until `shutdown` resolves.
pub async fn serve_until_with_config<F>(
    addr: SocketAddr,
    state: AppState,
    cfg: ArxConfig,
    shutdown: F,
) -> ArxResult<SocketAddr>
where
    F: Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| ArxError::Network(format!("failed to bind {addr}: {e}")))?;
    let bound_addr = listener
        .local_addr()
        .map_err(|e| ArxError::Network(format!("failed to read local_addr: {e}")))?;

    tracing::info!(%bound_addr, "APIResilience-X HTTP server listening");

    let app = build_router_with_config(state, cfg);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await
        .map_err(|e| ArxError::Network(format!("server error: {e}")))?;

    tracing::info!("APIResilience-X HTTP server shut down cleanly");
    Ok(bound_addr)
}
