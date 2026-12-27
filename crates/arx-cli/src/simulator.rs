//! Simulated External Dependency Environment (Customer, Payment, Inventory)
//! with deterministic baseline and 8 controlled change scenarios (Phase 2B & 2E).

use std::future::Future;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::net::TcpListener;

use arx_core::{ArxError, ArxResult};

/// Deterministic behavior mode for the simulated external APIs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SimScenario {
    /// Clean documented baseline contracts.
    #[default]
    Baseline,
    /// Scenario 1: `name` renamed to `display_name` (Customer API).
    RenameNameToDisplayName,
    /// Scenario 2: required `email` field removed (Customer API).
    RequiredFieldRemoved,
    /// Scenario 3: `amount_cents` JSON type changed from integer to string (Payment API).
    DataTypeChanged,
    /// Scenario 4: default `currency` (`USD` -> `EUR`) / `stock_qty` (`0` -> `-1`) changed.
    DefaultValueChanged,
    /// Scenario 5: pagination envelope changed from `{items, page, total}` to `{data.records, meta.cursor}`.
    PaginationChanged,
    /// Scenario 6: HTTP 429 rate limiting with `Retry-After` header (Payment API).
    RateLimited429,
    /// Scenario 7: HTTP 503 service unavailable (Inventory API).
    ServiceUnavailable503,
    /// Scenario 8: Valid JSON with changed semantic meaning (cents `2500` -> dollars `25.00`).
    SemanticMeaningChanged,
}

impl SimScenario {
    /// Parse a scenario name from CLI or HTTP control input.
    pub fn from_name(name: &str) -> ArxResult<Self> {
        match name.to_ascii_lowercase().as_str() {
            "baseline" => Ok(Self::Baseline),
            "rename" | "rename_name_to_display_name" => Ok(Self::RenameNameToDisplayName),
            "remove_required" | "required_field_removed" => Ok(Self::RequiredFieldRemoved),
            "type_change" | "data_type_changed" => Ok(Self::DataTypeChanged),
            "default_change" | "default_value_changed" => Ok(Self::DefaultValueChanged),
            "pagination" | "pagination_changed" => Ok(Self::PaginationChanged),
            "rate_limit" | "429" | "rate_limited_429" | "rate_limited429" => {
                Ok(Self::RateLimited429)
            }
            "unavailable" | "503" | "service_unavailable_503" | "service_unavailable503" => {
                Ok(Self::ServiceUnavailable503)
            }
            "semantic" | "semantic_meaning_changed" => Ok(Self::SemanticMeaningChanged),
            other => Err(ArxError::Validation(format!(
                "unknown simulator scenario '{other}'"
            ))),
        }
    }
}

/// Shared mutable scenario state for an individual simulated service.
#[derive(Clone)]
pub struct SimServiceState {
    /// Service name (`customer`, `payment`, `inventory`).
    pub service_name: &'static str,
    /// Active scenario.
    pub scenario: Arc<RwLock<SimScenario>>,
}

impl SimServiceState {
    /// Create a new service state with an initial scenario.
    pub fn new(service_name: &'static str, initial: SimScenario) -> Self {
        Self {
            service_name,
            scenario: Arc::new(RwLock::new(initial)),
        }
    }

    /// Read current scenario.
    pub fn current(&self) -> SimScenario {
        *self
            .scenario
            .read()
            .expect("simulator scenario rwlock poisoned")
    }

    /// Switch active scenario deterministically.
    pub fn set_scenario(&self, next: SimScenario) {
        let mut guard = self
            .scenario
            .write()
            .expect("simulator scenario rwlock poisoned");
        *guard = next;
    }
}

#[derive(Debug, Deserialize)]
struct SetScenarioBody {
    scenario: SimScenario,
}

async fn sim_health(State(state): State<SimServiceState>) -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(json!({
            "status": "ok",
            "service": state.service_name,
            "scenario": state.current(),
        })),
    )
}

async fn set_sim_scenario(
    State(state): State<SimServiceState>,
    Json(body): Json<SetScenarioBody>,
) -> impl IntoResponse {
    state.set_scenario(body.scenario);
    (
        StatusCode::OK,
        Json(json!({
            "service": state.service_name,
            "scenario": body.scenario,
        })),
    )
}

/// Build the simulated Customer API router (`GET /users`, `GET /users/{id}`).
pub fn customer_router(state: SimServiceState) -> Router {
    Router::new()
        .route("/healthz", get(sim_health))
        .route("/_sim/scenario", post(set_sim_scenario))
        .route("/users", get(customer_list_users))
        .route("/users/:id", get(customer_get_user))
        .with_state(state)
}

async fn customer_list_users(State(state): State<SimServiceState>) -> Response {
    match state.current() {
        SimScenario::RenameNameToDisplayName => Json(json!({
            "items": [
                {"id": "usr_1", "display_name": "Ada Lovelace", "email": "ada@example.com"},
                {"id": "usr_2", "display_name": "Alan Turing", "email": "alan@example.com"}
            ],
            "page": 1,
            "total": 2
        }))
        .into_response(),
        SimScenario::PaginationChanged => Json(json!({
            "data": {
                "records": [
                    {"id": "usr_1", "name": "Ada Lovelace", "email": "ada@example.com"},
                    {"id": "usr_2", "name": "Alan Turing", "email": "alan@example.com"}
                ]
            },
            "meta": {"cursor": "cur_next_002", "has_more": false}
        }))
        .into_response(),
        _ => Json(json!({
            "items": [
                {"id": "usr_1", "name": "Ada Lovelace", "email": "ada@example.com"},
                {"id": "usr_2", "name": "Alan Turing", "email": "alan@example.com"}
            ],
            "page": 1,
            "total": 2
        }))
        .into_response(),
    }
}

async fn customer_get_user(
    State(state): State<SimServiceState>,
    Path(id): Path<String>,
) -> Response {
    match state.current() {
        SimScenario::RenameNameToDisplayName => Json(json!({
            "id": id,
            "display_name": "Ada Lovelace",
            "email": "ada@example.com",
            "tier": "enterprise"
        }))
        .into_response(),
        SimScenario::RequiredFieldRemoved => Json(json!({
            "id": id,
            "name": "Ada Lovelace",
            "tier": "enterprise"
        }))
        .into_response(),
        _ => Json(json!({
            "id": id,
            "name": "Ada Lovelace",
            "email": "ada@example.com",
            "tier": "enterprise"
        }))
        .into_response(),
    }
}

/// Build the simulated Payment API router (`GET /payments/{id}`, `POST /payments`).
pub fn payment_router(state: SimServiceState) -> Router {
    Router::new()
        .route("/healthz", get(sim_health))
        .route("/_sim/scenario", post(set_sim_scenario))
        .route("/payments/:id", get(payment_get))
        .route("/payments", post(payment_create))
        .with_state(state)
}

async fn payment_get(State(state): State<SimServiceState>, Path(id): Path<String>) -> Response {
    match state.current() {
        SimScenario::DataTypeChanged => Json(json!({
            "payment_id": id,
            "amount_cents": "2500",
            "currency": "USD",
            "status": "SETTLED"
        }))
        .into_response(),
        SimScenario::DefaultValueChanged => Json(json!({
            "payment_id": id,
            "amount_cents": 2500,
            "currency": "EUR",
            "status": "SETTLED"
        }))
        .into_response(),
        SimScenario::SemanticMeaningChanged => Json(json!({
            "payment_id": id,
            "amount": 25.00,
            "currency": "USD",
            "status": "SETTLED"
        }))
        .into_response(),
        _ => Json(json!({
            "payment_id": id,
            "amount_cents": 2500,
            "currency": "USD",
            "status": "SETTLED"
        }))
        .into_response(),
    }
}

async fn payment_create(State(state): State<SimServiceState>) -> Response {
    match state.current() {
        SimScenario::RateLimited429 => (
            StatusCode::TOO_MANY_REQUESTS,
            [(header::RETRY_AFTER, "30")],
            Json(json!({
                "error": "rate_limit_exceeded",
                "retry_after_seconds": 30
            })),
        )
            .into_response(),
        SimScenario::DataTypeChanged => (
            StatusCode::CREATED,
            Json(json!({
                "payment_id": "pay_1001",
                "amount_cents": "2500",
                "currency": "USD",
                "status": "PENDING"
            })),
        )
            .into_response(),
        SimScenario::DefaultValueChanged => (
            StatusCode::CREATED,
            Json(json!({
                "payment_id": "pay_1001",
                "amount_cents": 2500,
                "currency": "EUR",
                "status": "PENDING"
            })),
        )
            .into_response(),
        SimScenario::SemanticMeaningChanged => (
            StatusCode::CREATED,
            Json(json!({
                "payment_id": "pay_1001",
                "amount": 25.00,
                "currency": "USD",
                "status": "PENDING"
            })),
        )
            .into_response(),
        _ => (
            StatusCode::CREATED,
            Json(json!({
                "payment_id": "pay_1001",
                "amount_cents": 2500,
                "currency": "USD",
                "status": "PENDING"
            })),
        )
            .into_response(),
    }
}

/// Build the simulated Inventory API router (`GET /products`, `GET /products/{id}`).
pub fn inventory_router(state: SimServiceState) -> Router {
    Router::new()
        .route("/healthz", get(sim_health))
        .route("/_sim/scenario", post(set_sim_scenario))
        .route("/products", get(inventory_list_products))
        .route("/products/:id", get(inventory_get_product))
        .with_state(state)
}

async fn inventory_list_products(State(state): State<SimServiceState>) -> Response {
    match state.current() {
        SimScenario::PaginationChanged => Json(json!({
            "data": {
                "records": [
                    {"sku": "sku_100", "title": "Resilient Gateway", "stock_qty": 12}
                ]
            },
            "meta": {"cursor": "inv_cur_2", "has_more": true}
        }))
        .into_response(),
        _ => Json(json!({
            "items": [
                {"sku": "sku_100", "title": "Resilient Gateway", "stock_qty": 12}
            ],
            "page": 1,
            "total": 1
        }))
        .into_response(),
    }
}

async fn inventory_get_product(
    State(state): State<SimServiceState>,
    Path(id): Path<String>,
) -> Response {
    match state.current() {
        SimScenario::ServiceUnavailable503 => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "error": "service_unavailable",
                "message": "inventory backend temporarily unavailable"
            })),
        )
            .into_response(),
        SimScenario::DefaultValueChanged => Json(json!({
            "sku": id,
            "title": "Resilient Gateway",
            "stock_qty": -1,
            "in_stock": false
        }))
        .into_response(),
        _ => Json(json!({
            "sku": id,
            "title": "Resilient Gateway",
            "stock_qty": 0,
            "in_stock": false
        }))
        .into_response(),
    }
}

/// Bind and serve a simulator router on `addr` until `shutdown` resolves.
pub async fn serve_simulator<F>(
    addr: SocketAddr,
    router: Router,
    shutdown: F,
) -> ArxResult<SocketAddr>
where
    F: Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| ArxError::Network(format!("failed to bind simulator {addr}: {e}")))?;
    let bound = listener
        .local_addr()
        .map_err(|e| ArxError::Network(format!("failed to get simulator local_addr: {e}")))?;
    tokio::spawn(async move {
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(shutdown)
            .await;
    });
    Ok(bound)
}
