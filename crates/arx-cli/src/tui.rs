//! Interactive terminal user interface (`arx tui`) powered by Ratatui and Crossterm.
//!
//! Uses the Graphite + Burnt Orange theme and reads exclusively from live
//! SQLite state, audit logs, and local HTTP simulator health endpoints.

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Bar, BarChart, BarGroup, Block, BorderType, Borders, Cell, Clear, Gauge, Paragraph, Row,
    Sparkline, Table, Tabs, Wrap,
};
use ratatui::{Frame, Terminal};
use serde_json::json;

use arx_adapter::{
    compute_ops_sha256, validate_adapter_spec, AdapterSynthesizer, RestrictedTransformInterpreter,
};
use arx_core::models::ExplainableDriftReport;
use arx_core::{
    AdapterLifecycleState, AdapterProposal, AdapterSandbox, ApiEndpoint, ApiObservation, ArxConfig,
    ArxError, ArxResult, AuditEntry, AuditEntryInput, AuditSink, Clock, DependencyEdge,
    DependencyNode, EndpointId, HttpMethod, ImpactAnalysisRun, SandboxLimits, StateStore,
    SystemClock,
};
use arx_drift::{BehaviouralDriftEngine, FingerprintBuilder, ImpactAnalysisEngine};
use arx_probe::{validate_outbound_url, ApiObserver, BoundedHttpClient};
use arx_store::{JsonlAuditSink, SqliteStore};

use crate::api::SimTargets;

const GRAPHITE_BG: Color = Color::Rgb(24, 25, 28);
const SURFACE_BG: Color = Color::Rgb(37, 39, 45);
const BURNT_ORANGE: Color = Color::Rgb(240, 120, 54);
const WARM_WHITE: Color = Color::Rgb(244, 232, 220);
const MUTED_GREY: Color = Color::Rgb(156, 163, 175);
const HEALTHY_GREEN: Color = Color::Rgb(134, 239, 172);
const WARN_YELLOW: Color = Color::Rgb(253, 224, 71);
const CRIT_RED: Color = Color::Rgb(252, 165, 165);
const INFO_SKY: Color = Color::Rgb(125, 211, 252);

/// Active navigation tab in `arx tui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuiTab {
    /// Overview & live simulator health.
    Overview = 0,
    /// Registered endpoints and recent HTTP observations.
    Endpoints = 1,
    /// Behavioural drift intelligence.
    Drift = 2,
    /// Dependency graph nodes and directed edges.
    Dependencies = 3,
    /// Adapter-aware impact analysis runs.
    Impact = 4,
    /// Safe adapter proposals and recovery proof.
    Adapters = 5,
    /// Hash-chained audit log and transactional outbox.
    Audit = 6,
    /// Contextual command and keyboard help.
    Help = 7,
}

impl TuiTab {
    /// Ordered list of all TUI tabs.
    pub const ALL: [TuiTab; 8] = [
        TuiTab::Overview,
        TuiTab::Endpoints,
        TuiTab::Drift,
        TuiTab::Dependencies,
        TuiTab::Impact,
        TuiTab::Adapters,
        TuiTab::Audit,
        TuiTab::Help,
    ];

    /// Display label for tab bar.
    pub fn label(self) -> &'static str {
        match self {
            TuiTab::Overview => "1:Overview",
            TuiTab::Endpoints => "2:Endpoints",
            TuiTab::Drift => "3:Drift",
            TuiTab::Dependencies => "4:Topology",
            TuiTab::Impact => "5:Impact",
            TuiTab::Adapters => "6:Adapters",
            TuiTab::Audit => "7:Audit",
            TuiTab::Help => "8:Help",
        }
    }

    /// Cycle to the next tab.
    pub fn next(self) -> Self {
        let idx = (self as usize + 1) % Self::ALL.len();
        Self::ALL[idx]
    }

    /// Cycle to the previous tab.
    pub fn prev(self) -> Self {
        let idx = (self as usize + Self::ALL.len() - 1) % Self::ALL.len();
        Self::ALL[idx]
    }
}

/// Live health status for a simulated service.
#[derive(Debug, Clone)]
pub struct SimHealth {
    /// Service label.
    pub label: String,
    /// Base URL.
    pub base_url: String,
    /// Whether `/healthz` responded 2xx.
    pub online: bool,
    /// Active scenario name if reported.
    pub scenario: String,
}

/// Outbox row summary displayed in the Audit tab.
#[derive(Debug, Clone)]
pub struct OutboxSummary {
    /// Outbox event ID.
    pub outbox_id: String,
    /// Delivery status.
    pub status: String,
    /// Delivery attempts count.
    pub attempts: i64,
}

/// Snapshot of live backend state rendered by the TUI.
#[derive(Debug, Clone)]
pub struct TuiState {
    /// Whether the branded startup splash is currently visible.
    pub show_splash: bool,
    /// Currently selected tab.
    pub active_tab: TuiTab,
    /// Registered API endpoints.
    pub endpoints: Vec<ApiEndpoint>,
    /// Selected endpoint index.
    pub selected_ep_idx: usize,
    /// Recent observations for the selected endpoint.
    pub observations: Vec<ApiObservation>,
    /// Latest drift report computed for the selected endpoint.
    pub drift_report: Option<ExplainableDriftReport>,
    /// Dependency graph nodes.
    pub nodes: Vec<DependencyNode>,
    /// Dependency graph edges.
    pub edges: Vec<DependencyEdge>,
    /// Recent impact analysis runs.
    pub impact_runs: Vec<ImpactAnalysisRun>,
    /// Adapter proposals.
    pub adapters: Vec<AdapterProposal>,
    /// Selected adapter index.
    pub selected_adapter_idx: usize,
    /// Recent audit log entries.
    pub audit_entries: Vec<AuditEntry>,
    /// Whether the audit hash chain verified cleanly.
    pub audit_chain_ok: bool,
    /// Outbox records.
    pub outbox: Vec<OutboxSummary>,
    /// Live simulator health checks.
    pub sims: Vec<SimHealth>,
    /// Last recovery proof output JSON.
    pub recovery_preview: Option<String>,
    /// Status or error message shown in the footer.
    pub status_line: String,
    /// Whether the status line represents an error.
    pub status_is_err: bool,
    /// Animation frame counter for live spinner & signal pulse.
    pub tick: u64,
    /// Interactive modal state for registering a new endpoint (`n`).
    pub endpoint_modal: NewEndpointModal,
}

/// Interactive 5-field modal for registering a new upstream API endpoint in `arx tui`.
#[derive(Debug, Clone)]
pub struct NewEndpointModal {
    /// Whether the modal is currently open.
    pub open: bool,
    /// Active field index (0..5).
    pub active_field: usize,
    /// Field values: `[endpoint_id, service_name, method, path_template, base_url]`.
    pub fields: [String; 5],
    /// Inline validation or persistence error, if any.
    pub error: Option<String>,
}

impl Default for NewEndpointModal {
    fn default() -> Self {
        Self {
            open: false,
            active_field: 0,
            fields: [
                String::new(),
                String::new(),
                "GET".to_string(),
                "/".to_string(),
                "http://127.0.0.1:9101".to_string(),
            ],
            error: None,
        }
    }
}

impl Default for TuiState {
    fn default() -> Self {
        Self {
            show_splash: true,
            active_tab: TuiTab::Overview,
            endpoints: Vec::new(),
            selected_ep_idx: 0,
            observations: Vec::new(),
            drift_report: None,
            nodes: Vec::new(),
            edges: Vec::new(),
            impact_runs: Vec::new(),
            adapters: Vec::new(),
            selected_adapter_idx: 0,
            audit_entries: Vec::new(),
            audit_chain_ok: true,
            outbox: Vec::new(),
            sims: Vec::new(),
            recovery_preview: None,
            status_line:
                "Press [n] new endpoint · [o] observe · [f] fingerprint · [1-8] tabs · [q] quit"
                    .to_string(),
            status_is_err: false,
            tick: 0,
            endpoint_modal: NewEndpointModal::default(),
        }
    }
}

impl TuiState {
    /// Currently selected endpoint, if any.
    pub fn selected_endpoint(&self) -> Option<&ApiEndpoint> {
        self.endpoints.get(self.selected_ep_idx)
    }

    /// Refresh all state from SQLite, the JSONL audit sink, and simulator `/healthz`.
    pub async fn refresh(
        &mut self,
        store: &SqliteStore,
        audit: &JsonlAuditSink,
        sims: &SimTargets,
    ) -> ArxResult<()> {
        self.endpoints = store.list_endpoints()?;
        if self.selected_ep_idx >= self.endpoints.len() && !self.endpoints.is_empty() {
            self.selected_ep_idx = 0;
        }
        if let Some(ep) = self.endpoints.get(self.selected_ep_idx) {
            self.observations = store.list_observations(Some(&ep.endpoint_id), 20)?;
        } else {
            self.observations.clear();
        }
        self.nodes = store.list_dependency_nodes()?;
        self.edges = store.list_dependency_edges()?;
        self.impact_runs = store.list_impact_runs(None, 20)?;
        self.adapters = store.list_adapter_proposals(None, 50)?;
        if self.selected_adapter_idx >= self.adapters.len() && !self.adapters.is_empty() {
            self.selected_adapter_idx = 0;
        }
        self.audit_chain_ok = audit.verify_chain().is_ok();
        self.audit_entries = audit.read_entries(30)?.into_iter().rev().collect();
        self.outbox = store
            .list_audit_outbox(None)?
            .into_iter()
            .map(|(outbox_id, status, attempts, _)| OutboxSummary {
                outbox_id,
                status,
                attempts,
            })
            .collect();
        self.sims = probe_sim_health(sims).await;
        Ok(())
    }
}

async fn probe_sim_health(sims: &SimTargets) -> Vec<SimHealth> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(600))
        .build()
        .ok();
    let targets = [
        ("Customer API", &sims.customer_url),
        ("Payment API", &sims.payment_url),
        ("Inventory API", &sims.inventory_url),
    ];
    let mut out = Vec::with_capacity(targets.len());
    for (label, base) in targets {
        let mut online = false;
        let mut scenario = "unknown".to_string();
        if let Some(c) = &client {
            if let Ok(resp) = c.get(format!("{base}/healthz")).send().await {
                if resp.status().is_success() {
                    online = true;
                    if let Ok(v) = resp.json::<serde_json::Value>().await {
                        if let Some(sc) = v.get("scenario").and_then(|s| s.as_str()) {
                            scenario = sc.to_string();
                        } else {
                            scenario = "baseline".to_string();
                        }
                    }
                }
            }
        }
        out.push(SimHealth {
            label: label.to_string(),
            base_url: base.clone(),
            online,
            scenario,
        });
    }
    out
}

/// Launch the interactive `arx tui` terminal workspace.
pub async fn run_tui(
    store: Arc<SqliteStore>,
    audit: Arc<JsonlAuditSink>,
    cfg: ArxConfig,
    sims: SimTargets,
) -> ArxResult<()> {
    let mut state = TuiState::default();
    if let Err(err) = state.refresh(&store, &audit, &sims).await {
        state.status_line = format!("Initial load warning: {err}");
        state.status_is_err = true;
    }

    enable_raw_mode().map_err(|e| ArxError::Internal(e.to_string()))?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen).map_err(|e| ArxError::Internal(e.to_string()))?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).map_err(|e| ArxError::Internal(e.to_string()))?;

    let loop_res = run_event_loop(&mut terminal, &mut state, &store, &audit, &cfg, &sims).await;

    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();

    loop_res
}

async fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    state: &mut TuiState,
    store: &Arc<SqliteStore>,
    audit: &Arc<JsonlAuditSink>,
    cfg: &ArxConfig,
    sims: &SimTargets,
) -> ArxResult<()> {
    loop {
        terminal
            .draw(|f| render_ui(f, state))
            .map_err(|e| ArxError::Internal(e.to_string()))?;

        state.tick = state.tick.wrapping_add(1);
        if event::poll(Duration::from_millis(120)).map_err(|e| ArxError::Internal(e.to_string()))? {
            match event::read().map_err(|e| ArxError::Internal(e.to_string()))? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    if state.show_splash {
                        match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => break,
                            _ => {
                                state.show_splash = false;
                                continue;
                            }
                        }
                    }

                    if state.endpoint_modal.open {
                        match key.code {
                            KeyCode::Esc => {
                                state.endpoint_modal.open = false;
                                state.endpoint_modal.error = None;
                            }
                            KeyCode::Tab | KeyCode::Down => {
                                state.endpoint_modal.active_field =
                                    (state.endpoint_modal.active_field + 1) % 5;
                            }
                            KeyCode::BackTab | KeyCode::Up => {
                                state.endpoint_modal.active_field =
                                    (state.endpoint_modal.active_field + 4) % 5;
                            }
                            KeyCode::Backspace => {
                                let idx = state.endpoint_modal.active_field;
                                state.endpoint_modal.fields[idx].pop();
                            }
                            KeyCode::Char(ch) => {
                                let idx = state.endpoint_modal.active_field;
                                if !ch.is_control() && state.endpoint_modal.fields[idx].len() < 128
                                {
                                    state.endpoint_modal.fields[idx].push(ch);
                                }
                            }
                            KeyCode::Enter => {
                                submit_new_endpoint_modal(state, store, audit, cfg, sims).await;
                            }
                            _ => {}
                        }
                        continue;
                    }

                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        KeyCode::Char('n') => {
                            state.endpoint_modal = NewEndpointModal {
                                open: true,
                                ..NewEndpointModal::default()
                            };
                        }
                        KeyCode::Tab | KeyCode::Right => {
                            state.active_tab = state.active_tab.next();
                        }
                        KeyCode::BackTab | KeyCode::Left => {
                            state.active_tab = state.active_tab.prev();
                        }
                        KeyCode::Char(c @ '1'..='8') => {
                            let idx = (c as u8 - b'1') as usize;
                            state.active_tab = TuiTab::ALL[idx];
                        }
                        KeyCode::Char('j') | KeyCode::Down => match state.active_tab {
                            TuiTab::Adapters if !state.adapters.is_empty() => {
                                state.selected_adapter_idx =
                                    (state.selected_adapter_idx + 1) % state.adapters.len();
                            }
                            _ if !state.endpoints.is_empty() => {
                                state.selected_ep_idx =
                                    (state.selected_ep_idx + 1) % state.endpoints.len();
                                let _ = state.refresh(store, audit, sims).await;
                            }
                            _ => {}
                        },
                        KeyCode::Char('k') | KeyCode::Up => match state.active_tab {
                            TuiTab::Adapters if !state.adapters.is_empty() => {
                                state.selected_adapter_idx =
                                    (state.selected_adapter_idx + state.adapters.len() - 1)
                                        % state.adapters.len();
                            }
                            _ if !state.endpoints.is_empty() => {
                                state.selected_ep_idx =
                                    (state.selected_ep_idx + state.endpoints.len() - 1)
                                        % state.endpoints.len();
                                let _ = state.refresh(store, audit, sims).await;
                            }
                            _ => {}
                        },
                        KeyCode::Char('r') => match state.refresh(store, audit, sims).await {
                            Ok(()) => {
                                state.status_line =
                                    "Refreshed live SQLite, audit & simulator state.".to_string();
                                state.status_is_err = false;
                            }
                            Err(e) => {
                                state.status_line = format!("Refresh failed: {e}");
                                state.status_is_err = true;
                            }
                        },
                        KeyCode::Char('o') => {
                            run_observe_action(state, store, audit, cfg, sims).await;
                        }
                        KeyCode::Char('f') => {
                            run_fingerprint_action(state, store, audit, sims).await;
                        }
                        KeyCode::Char('d') => {
                            run_diff_action(state, store);
                        }
                        KeyCode::Char('i') => {
                            run_impact_action(state, store, audit, sims).await;
                        }
                        KeyCode::Char('p') => {
                            run_propose_action(state, store, audit, sims).await;
                        }
                        KeyCode::Char('v') => {
                            run_validate_action(state, store, audit, sims).await;
                        }
                        KeyCode::Char('y') => {
                            run_apply_action(state, store);
                        }
                        _ => {}
                    }
                }
                Event::Resize(_, _) => {}
                _ => {}
            }
        }
    }
    Ok(())
}

fn validate_tui_identifier(field: &str, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(format!("{field} must be 1..=64 characters"));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(format!(
            "{field} may only contain ASCII letters, digits, '-', '_', or '.'"
        ));
    }
    Ok(trimmed.to_string())
}

async fn submit_new_endpoint_modal(
    state: &mut TuiState,
    store: &Arc<SqliteStore>,
    audit: &Arc<JsonlAuditSink>,
    cfg: &ArxConfig,
    sims: &SimTargets,
) {
    let ep_id_str = match validate_tui_identifier("Endpoint ID", &state.endpoint_modal.fields[0]) {
        Ok(v) => v,
        Err(e) => {
            state.endpoint_modal.error = Some(e);
            return;
        }
    };
    let service_name =
        match validate_tui_identifier("Service Name", &state.endpoint_modal.fields[1]) {
            Ok(v) => v,
            Err(e) => {
                state.endpoint_modal.error = Some(e);
                return;
            }
        };
    let method_raw = state.endpoint_modal.fields[2].trim().to_ascii_uppercase();
    let method: HttpMethod = match serde_json::from_str(&format!("\"{method_raw}\"")) {
        Ok(m) => m,
        Err(_) => {
            state.endpoint_modal.error = Some(format!(
                "Unsupported HTTP method '{method_raw}' (use GET, POST, PUT, PATCH, DELETE)"
            ));
            return;
        }
    };
    let path_template = state.endpoint_modal.fields[3].trim().to_string();
    if path_template.is_empty()
        || !path_template.starts_with('/')
        || path_template.len() > 256
        || path_template
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        state.endpoint_modal.error =
            Some("API Path must start with '/', be 1..=256 chars, and have no spaces".to_string());
        return;
    }
    let base_url = state.endpoint_modal.fields[4]
        .trim()
        .trim_end_matches('/')
        .to_string();
    let full_target = format!("{base_url}{path_template}");
    if let Err(e) = validate_outbound_url(&full_target, cfg.allow_insecure_http_local) {
        state.endpoint_modal.error = Some(format!("URL blocked: {e}"));
        return;
    }
    let ep_id = EndpointId(ep_id_str.clone());
    match store.get_endpoint(&ep_id) {
        Ok(Some(_)) => {
            state.endpoint_modal.error = Some(format!("Endpoint '{ep_id_str}' already exists"));
            return;
        }
        Ok(None) => {}
        Err(e) => {
            state.endpoint_modal.error = Some(format!("Storage error: {e}"));
            return;
        }
    }

    let ep = ApiEndpoint {
        endpoint_id: ep_id,
        service_name: service_name.clone(),
        method,
        path_template: path_template.clone(),
        base_url: base_url.clone(),
        auth_profile: None,
        tags: BTreeMap::new(),
    };
    if let Err(e) = store.upsert_endpoint(&ep, SystemClock.now_utc_ms()) {
        state.endpoint_modal.error = Some(format!("Failed to save endpoint: {e}"));
        return;
    }
    let _ = audit.append(AuditEntryInput {
        actor: "arx-tui".to_string(),
        action: "ENDPOINT_REGISTERED".to_string(),
        resource_id: ep_id_str.clone(),
        payload: json!({
            "service_name": service_name,
            "method": method,
            "path_template": path_template,
            "base_url": base_url,
        }),
    });

    state.endpoint_modal.open = false;
    state.endpoint_modal.error = None;
    let _ = state.refresh(store, audit, sims).await;
    if let Some(pos) = state
        .endpoints
        .iter()
        .position(|e| e.endpoint_id.0 == ep_id_str)
    {
        state.selected_ep_idx = pos;
        let _ = state.refresh(store, audit, sims).await;
    }
    state.active_tab = TuiTab::Endpoints;
    state.status_line = format!(
        "Registered endpoint '{}' — press [o] to observe it live.",
        ep_id_str
    );
    state.status_is_err = false;
}

async fn run_fingerprint_action(
    state: &mut TuiState,
    store: &Arc<SqliteStore>,
    audit: &Arc<JsonlAuditSink>,
    sims: &SimTargets,
) {
    let Some(ep) = state.selected_endpoint().cloned() else {
        state.status_line = "No endpoint selected — press [n] to register one.".to_string();
        state.status_is_err = true;
        return;
    };
    let obs = match store.list_observations(Some(&ep.endpoint_id), 50) {
        Ok(o) if !o.is_empty() => o,
        Ok(_) => {
            state.status_line = format!(
                "No observations for '{}' yet — press [o] to observe first.",
                ep.endpoint_id.0
            );
            state.status_is_err = true;
            return;
        }
        Err(e) => {
            state.status_line = format!("Observation lookup failed: {e}");
            state.status_is_err = true;
            return;
        }
    };
    match FingerprintBuilder::from_observations(&ep.endpoint_id, &obs, SystemClock.now_utc_ms()) {
        Ok(fp) => {
            if let Err(e) = store.save_fingerprint(&fp) {
                state.status_line = format!("Failed to save fingerprint: {e}");
                state.status_is_err = true;
                return;
            }
            let _ = audit.append(AuditEntryInput {
                actor: "arx-tui".to_string(),
                action: "FINGERPRINT_BUILT".to_string(),
                resource_id: ep.endpoint_id.0.clone(),
                payload: json!({
                    "fingerprint_id": fp.fingerprint_id,
                    "sample_count": fp.sample_count,
                }),
            });
            let _ = state.refresh(store, audit, sims).await;
            state.status_line = format!(
                "Saved baseline fingerprint {} ({} samples).",
                fp.fingerprint_id, fp.sample_count
            );
            state.status_is_err = false;
        }
        Err(e) => {
            state.status_line = format!("Fingerprint build failed: {e}");
            state.status_is_err = true;
        }
    }
}

async fn run_observe_action(
    state: &mut TuiState,
    store: &Arc<SqliteStore>,
    audit: &Arc<JsonlAuditSink>,
    cfg: &ArxConfig,
    sims: &SimTargets,
) {
    let Some(ep) = state.selected_endpoint().cloned() else {
        state.status_line = "No endpoint selected.".to_string();
        state.status_is_err = true;
        return;
    };
    let client = match BoundedHttpClient::from_config(cfg) {
        Ok(c) => Arc::new(c),
        Err(e) => {
            state.status_line = format!("HTTP client error: {e}");
            state.status_is_err = true;
            return;
        }
    };
    let observer = ApiObserver::new(
        client,
        store.clone(),
        audit.clone(),
        Arc::new(SystemClock),
        cfg.json_max_depth,
    );
    match observer
        .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
        .await
    {
        Ok(obs) => {
            let _ = state.refresh(store, audit, sims).await;
            state.status_line = format!(
                "Observed {} -> status={} outcome={:?} ({}ms)",
                ep.endpoint_id.0,
                obs.status_code
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "-".to_string()),
                obs.outcome,
                obs.latency_ms
            );
            state.status_is_err = false;
        }
        Err(e) => {
            state.status_line = format!("Observe failed: {e}");
            state.status_is_err = true;
        }
    }
}

fn run_diff_action(state: &mut TuiState, store: &SqliteStore) {
    let Some(ep) = state.selected_endpoint().cloned() else {
        state.status_line = "No endpoint selected.".to_string();
        state.status_is_err = true;
        return;
    };
    match compute_drift(store, &ep.endpoint_id) {
        Ok(rpt) => {
            state.status_line = format!(
                "Drift {}: {:?} score={}/100",
                ep.endpoint_id.0, rpt.verdict.classification, rpt.verdict.impact_score
            );
            state.status_is_err = false;
            state.drift_report = Some(rpt);
            state.active_tab = TuiTab::Drift;
        }
        Err(e) => {
            state.status_line = format!("Drift diff failed: {e}");
            state.status_is_err = true;
        }
    }
}

fn compute_drift(
    store: &SqliteStore,
    endpoint_id: &EndpointId,
) -> ArxResult<ExplainableDriftReport> {
    let baseline = store
        .latest_fingerprint(endpoint_id)?
        .ok_or_else(|| ArxError::NotFound("no baseline fingerprint stored".to_string()))?;
    let recent = store.list_observations(Some(endpoint_id), 5)?;
    let now_ms = SystemClock.now_utc_ms();
    let candidate = FingerprintBuilder::from_observations(endpoint_id, &recent, now_ms)?;
    Ok(BehaviouralDriftEngine::analyze_fingerprints(
        &baseline,
        &candidate,
        &[],
        now_ms,
    ))
}

async fn run_impact_action(
    state: &mut TuiState,
    store: &Arc<SqliteStore>,
    audit: &Arc<JsonlAuditSink>,
    sims: &SimTargets,
) {
    let Some(ep) = state.selected_endpoint().cloned() else {
        state.status_line = "No endpoint selected.".to_string();
        state.status_is_err = true;
        return;
    };
    let report = match compute_drift(store, &ep.endpoint_id) {
        Ok(r) => r,
        Err(e) => {
            state.status_line = format!("Impact analysis requires drift report: {e}");
            state.status_is_err = true;
            return;
        }
    };
    let nodes = store.list_dependency_nodes().unwrap_or_default();
    let edges = store.list_dependency_edges().unwrap_or_default();
    let verified_active = store.verify_active_adapter_ready(&ep.endpoint_id).ok();
    let now_ms = SystemClock.now_utc_ms();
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
        Err(e) => {
            state.status_line = format!("Impact snapshot error: {e}");
            state.status_is_err = true;
            return;
        }
    };
    let audit_input = AuditEntryInput {
        actor: "arx-tui".to_string(),
        action: "IMPACT_ANALYSIS_RUN".to_string(),
        resource_id: run.run_id.clone(),
        payload: json!({
            "endpoint_id": ep.endpoint_id.0,
            "overall_impact_score": run.overall_impact_score,
            "blast_radius_count": run.blast_radius_count,
        }),
    };
    match store.save_impact_run_with_snapshot_audited(&run, &snapshot, &audit_input, now_ms) {
        Ok(()) => {
            let _ = store.flush_audit_outbox(audit.as_ref(), now_ms);
            let _ = state.refresh(store, audit, sims).await;
            state.status_line = format!(
                "Impact run {} saved: score={}/100 blast_radius={}",
                run.run_id, run.overall_impact_score, run.blast_radius_count
            );
            state.status_is_err = false;
            state.active_tab = TuiTab::Impact;
        }
        Err(e) => {
            state.status_line = format!("Failed to persist impact run: {e}");
            state.status_is_err = true;
        }
    }
}

async fn run_propose_action(
    state: &mut TuiState,
    store: &Arc<SqliteStore>,
    audit: &Arc<JsonlAuditSink>,
    sims: &SimTargets,
) {
    let Some(ep) = state.selected_endpoint().cloned() else {
        state.status_line = "No endpoint selected.".to_string();
        state.status_is_err = true;
        return;
    };
    let baseline = match store.latest_fingerprint(&ep.endpoint_id) {
        Ok(Some(b)) => b,
        Ok(None) => {
            state.status_line = "No baseline fingerprint stored.".to_string();
            state.status_is_err = true;
            return;
        }
        Err(e) => {
            state.status_line = format!("Fingerprint lookup failed: {e}");
            state.status_is_err = true;
            return;
        }
    };
    let report = match compute_drift(store, &ep.endpoint_id) {
        Ok(r) => r,
        Err(e) => {
            state.status_line = format!("Propose requires drift report: {e}");
            state.status_is_err = true;
            return;
        }
    };
    let next_ver = store.next_adapter_version(&ep.endpoint_id).unwrap_or(1);
    let now_ms = SystemClock.now_utc_ms();
    let proposal = match AdapterSynthesizer::synthesize(&report, &baseline, next_ver, now_ms) {
        Ok(p) => p,
        Err(e) => {
            state.status_line = format!("Adapter synthesis rejected: {e}");
            state.status_is_err = true;
            return;
        }
    };
    match store.save_adapter_proposal(&proposal, "arx-tui", None, now_ms) {
        Ok(()) => {
            let _ = state.refresh(store, audit, sims).await;
            state.status_line = format!(
                "Proposed adapter {} ({:?}) — validate, regress, and approve before activation.",
                proposal.spec.adapter_id.0, proposal.safety_class
            );
            state.status_is_err = false;
            state.active_tab = TuiTab::Adapters;
        }
        Err(e) => {
            state.status_line = format!("Failed to save proposal: {e}");
            state.status_is_err = true;
        }
    }
}

async fn run_validate_action(
    state: &mut TuiState,
    store: &Arc<SqliteStore>,
    audit: &Arc<JsonlAuditSink>,
    sims: &SimTargets,
) {
    let Some(prop) = state.adapters.get(state.selected_adapter_idx).cloned() else {
        state.status_line = "No adapter selected.".to_string();
        state.status_is_err = true;
        return;
    };
    let now_ms = SystemClock.now_utc_ms();
    let _ = store.transition_adapter_state(
        &prop.spec.adapter_id,
        AdapterLifecycleState::Validating,
        "arx-tui",
        None,
        now_ms,
    );
    let recomputed = match compute_ops_sha256(&prop.spec.transform_ops) {
        Ok(h) => h,
        Err(e) => {
            state.status_line = format!("SHA-256 error: {e}");
            state.status_is_err = true;
            return;
        }
    };
    if recomputed != prop.spec.artifact_sha256 {
        state.status_line = "Artifact SHA-256 mismatch!".to_string();
        state.status_is_err = true;
        return;
    }
    match validate_adapter_spec(&prop.spec, SandboxLimits::default()) {
        Ok(()) => {
            if let Err(e) = store.transition_adapter_state(
                &prop.spec.adapter_id,
                AdapterLifecycleState::Validated,
                "arx-tui",
                Some("AST validated"),
                now_ms,
            ) {
                state.status_line = format!("Validation save error: {e}");
                state.status_is_err = true;
                return;
            }
            let _ = state.refresh(store, audit, sims).await;
            state.status_line = format!("Adapter {} AST validated.", prop.spec.adapter_id.0);
            state.status_is_err = false;
        }
        Err(e) => {
            let _ = store.transition_adapter_state(
                &prop.spec.adapter_id,
                AdapterLifecycleState::Rejected,
                "arx-tui",
                Some(&e.to_string()),
                now_ms,
            );
            state.status_line = format!("AST validation rejected: {e}");
            state.status_is_err = true;
        }
    }
}

fn run_apply_action(state: &mut TuiState, store: &SqliteStore) {
    let Some(ep) = state.selected_endpoint().cloned() else {
        state.status_line = "No endpoint selected.".to_string();
        state.status_is_err = true;
        return;
    };
    let Some(obs) = state.observations.iter().find(|o| o.body_json.is_some()) else {
        state.status_line = "No JSON observation available to test recovery.".to_string();
        state.status_is_err = true;
        return;
    };
    let Some(payload) = obs.body_json.as_ref() else {
        return;
    };
    let active = match store.verify_active_adapter_ready(&ep.endpoint_id) {
        Ok(a) => a,
        Err(e) => {
            state.status_line = format!("Active adapter unavailable: {e}");
            state.status_is_err = true;
            return;
        }
    };
    let interp = RestrictedTransformInterpreter;
    match interp.apply(&active.spec, payload, SandboxLimits::default()) {
        Ok(recovered) => {
            state.recovery_preview = serde_json::to_string_pretty(&recovered).ok();
            state.status_line = format!(
                "Applied active adapter {} cleanly.",
                active.spec.adapter_id.0
            );
            state.status_is_err = false;
        }
        Err(e) => {
            state.status_line = format!("Apply failed: {e}");
            state.status_is_err = true;
        }
    }
}

/// Render the full Ratatui frame for the current `TuiState`.
pub fn render_ui(frame: &mut Frame<'_>, state: &TuiState) {
    let area = frame.area();
    frame.render_widget(
        Block::default().style(Style::default().bg(GRAPHITE_BG).fg(WARM_WHITE)),
        area,
    );

    if area.width < 48 || area.height < 14 {
        let warn =
            Paragraph::new("Terminal too small (min 48x14). Resize to view APIResilience-X.")
                .style(Style::default().fg(WARN_YELLOW).bg(GRAPHITE_BG))
                .wrap(Wrap { trim: true });
        frame.render_widget(warn, area);
        return;
    }

    if state.show_splash {
        render_splash(frame, area, state);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(3),
        ])
        .split(area);

    render_header(frame, chunks[0], state);
    render_tabs(frame, chunks[1], state);

    match state.active_tab {
        TuiTab::Overview => render_overview(frame, chunks[2], state),
        TuiTab::Endpoints => render_endpoints(frame, chunks[2], state),
        TuiTab::Drift => render_drift(frame, chunks[2], state),
        TuiTab::Dependencies => render_dependencies(frame, chunks[2], state),
        TuiTab::Impact => render_impact(frame, chunks[2], state),
        TuiTab::Adapters => render_adapters(frame, chunks[2], state),
        TuiTab::Audit => render_audit(frame, chunks[2], state),
        TuiTab::Help => render_help(frame, chunks[2]),
    }

    render_footer(frame, chunks[3], state);

    if state.endpoint_modal.open {
        render_endpoint_modal(frame, area, state);
    }
}

fn render_endpoint_modal(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let width = area.width.saturating_sub(8).clamp(32, 72);
    let height = area.height.saturating_sub(4).clamp(14, 18);
    let popup = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, popup);

    let block = Block::default()
        .title(Span::styled(
            " New Upstream Endpoint ([Tab] Field · [Enter] Save · [Esc] Cancel) ",
            Style::default()
                .fg(BURNT_ORANGE)
                .add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BURNT_ORANGE))
        .style(Style::default().bg(GRAPHITE_BG).fg(WARM_WHITE));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    let labels = [
        ("Endpoint ID  ", "e.g. inv-item-1 (no spaces)"),
        ("Service Name ", "e.g. inventory"),
        ("Method       ", "GET / POST / PUT / PATCH / DELETE"),
        ("API Path     ", "e.g. /items/itm_1"),
        ("Base URL     ", "e.g. http://127.0.0.1:9103 or https://..."),
    ];
    let mut lines: Vec<Line<'_>> = Vec::with_capacity(11);
    lines.push(Line::from(Span::styled(
        "Register a new endpoint directly into SQLite + Audit Log:",
        Style::default().fg(MUTED_GREY),
    )));
    lines.push(Line::from(""));

    for (idx, (label, hint)) in labels.iter().enumerate() {
        let active = idx == state.endpoint_modal.active_field;
        let val = &state.endpoint_modal.fields[idx];
        let display = if val.is_empty() && !active {
            hint.to_string()
        } else if active {
            format!("{val}▌")
        } else {
            val.clone()
        };
        let label_style = if active {
            Style::default()
                .fg(BURNT_ORANGE)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(MUTED_GREY)
        };
        let val_style = if val.is_empty() && !active {
            Style::default().fg(Color::Rgb(107, 114, 128))
        } else if active {
            Style::default().fg(WARM_WHITE).bg(SURFACE_BG)
        } else {
            Style::default().fg(WARM_WHITE)
        };
        lines.push(Line::from(vec![
            Span::styled(if active { " › " } else { "   " }, label_style),
            Span::styled(*label, label_style),
            Span::styled(": ", Style::default().fg(MUTED_GREY)),
            Span::styled(display, val_style),
        ]));
    }

    lines.push(Line::from(""));
    if let Some(err) = &state.endpoint_modal.error {
        lines.push(Line::from(Span::styled(
            format!(" ✕ {err}"),
            Style::default().fg(CRIT_RED),
        )));
    } else {
        lines.push(Line::from(Span::styled(
            " Tip: Simulators run on 127.0.0.1:9101 (cust), :9102 (pay), :9103 (inv)",
            Style::default().fg(INFO_SKY),
        )));
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn panel_block(title: &str) -> Block<'_> {
    Block::default()
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(WARM_WHITE).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(63, 67, 78)))
        .style(Style::default().bg(SURFACE_BG).fg(WARM_WHITE))
}

type Rgb = (u8, u8, u8);

const LOGO_X: f32 = 16.0;
const LOGO_Y: f32 = 16.0;
const LOGO_W: f32 = 448.0;
const LOGO_H: f32 = 378.0;

fn in_poly(x: f32, y: f32, p: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = p.len() - 1;
    for i in 0..p.len() {
        let ((xi, yi), (xj, yj)) = (p[i], p[j]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn near_line(x: f32, y: f32, a: (f32, f32), b: (f32, f32), width: f32) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy) <= width / 2.0
}

fn logo_color(x: f32, y: f32, bg: Rgb) -> Rgb {
    const DARK: Rgb = (66, 68, 82);
    const ORANGE: Rgb = (250, 114, 34);
    const SHADE: Rgb = (170, 82, 32);
    const CREAM: Rgb = (244, 232, 220);
    const CORE: Rgb = (24, 25, 28);
    const HUB: (f32, f32) = (248.0, 205.0);

    let mut c = bg;
    if in_poly(
        x,
        y,
        &[
            (130.0, 18.0),
            (192.0, 18.0),
            (328.0, 205.0),
            (192.0, 392.0),
            (130.0, 392.0),
            (266.0, 205.0),
        ],
    ) {
        c = DARK;
    }
    if in_poly(
        x,
        y,
        &[
            (355.0, 19.0),
            (449.0, 19.0),
            (320.0, 205.0),
            (449.0, 391.0),
            (355.0, 391.0),
            (240.0, 205.0),
        ],
    ) {
        c = ORANGE;
    }
    if in_poly(
        x,
        y,
        &[
            (380.0, 65.0),
            (413.0, 65.0),
            (316.0, 205.0),
            (413.0, 345.0),
            (380.0, 345.0),
            (290.0, 205.0),
        ],
    ) {
        c = SHADE;
    }
    if near_line(x, y, (67.0, 205.0), HUB, 20.0) {
        c = ORANGE;
    }
    if near_line(x, y, (108.0, 65.0), HUB, 19.0)
        || near_line(x, y, (108.0, 345.0), HUB, 19.0)
        || near_line(x, y, HUB, (392.0, 205.0), 19.0)
    {
        c = CREAM;
    }
    if in_poly(
        x,
        y,
        &[
            (370.0, 172.0),
            (395.0, 147.0),
            (462.0, 205.0),
            (395.0, 263.0),
            (370.0, 238.0),
            (404.0, 205.0),
        ],
    ) {
        c = ORANGE;
    }
    for (cx, cy, r) in [
        (108.0_f32, 65.0_f32, 49.0_f32),
        (67.0, 205.0, 49.0),
        (108.0, 345.0, 49.0),
        (248.0, 205.0, 54.0),
    ] {
        let d = (x - cx).hypot(y - cy);
        if d <= r * 0.42 {
            c = ORANGE;
        } else if d <= r * 0.68 {
            c = CORE;
        } else if d <= r {
            c = CREAM;
        }
    }
    c
}

fn logo_pixels(cols: usize, rows: usize, bg: Rgb) -> Vec<Vec<Rgb>> {
    // Sharp center-pixel sampling (zero blur) for crisp terminal edges.
    let (sx, sy) = (LOGO_W / cols as f32, LOGO_H / (rows * 2) as f32);
    (0..rows * 2)
        .map(|py| {
            let y = LOGO_Y + (py as f32 + 0.5) * sy;
            (0..cols)
                .map(|px| {
                    let x = LOGO_X + (px as f32 + 0.5) * sx;
                    logo_color(x, y, bg)
                })
                .collect()
        })
        .collect()
}

fn logo_lines(cols: usize, rows: usize) -> Vec<Line<'static>> {
    let px = logo_pixels(cols, rows, (24, 25, 28));
    let rgb = |c: Rgb| Color::Rgb(c.0, c.1, c.2);
    px.as_chunks::<2>()
        .0
        .iter()
        .map(|[top_row, bot_row]| {
            Line::from(
                top_row
                    .iter()
                    .zip(bot_row)
                    .map(|(&top, &bot)| {
                        Span::styled("▀", Style::default().fg(rgb(top)).bg(rgb(bot)))
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .collect()
}

fn claude_spinner(tick: u64) -> &'static str {
    const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    FRAMES[(tick as usize) % FRAMES.len()]
}

fn animated_pulse(tick: u64) -> String {
    let pos = (tick as usize) % 6;
    let mut s = String::from(" ");
    for i in 0..6 {
        if i == pos {
            s.push('●');
        } else {
            s.push('━');
        }
    }
    s.push('▶');
    s
}

fn render_splash(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(BURNT_ORANGE))
        .style(Style::default().bg(GRAPHITE_BG).fg(WARM_WHITE))
        .title(Span::styled(
            " APIResilience-X v0.1.0 // Terminal Workspace ",
            Style::default()
                .fg(BURNT_ORANGE)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let cols_split = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(38), Constraint::Min(36)])
        .split(inner);

    let logo_rows = (inner.height as usize).saturating_sub(2).min(13);
    let logo_cols = ((logo_rows * 2) * LOGO_W as usize / LOGO_H as usize)
        .min(cols_split[0].width.saturating_sub(4) as usize)
        .max(20);
    let mut left_lines = vec![Line::from("")];
    left_lines.extend(logo_lines(logo_cols, logo_rows));
    frame.render_widget(
        Paragraph::new(left_lines).alignment(ratatui::layout::Alignment::Center),
        cols_split[0],
    );

    let active_adapters = state
        .adapters
        .iter()
        .filter(|a| a.lifecycle_state == AdapterLifecycleState::Active)
        .count();
    let bold = |c: Color| Style::default().fg(c).add_modifier(Modifier::BOLD);
    let muted = Style::default().fg(MUTED_GREY);
    let spin = claude_spinner(state.tick);
    let pulse = animated_pulse(state.tick);

    let right_lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("APIResilience-X ", bold(WARM_WHITE)),
            Span::styled("v0.1.0", bold(BURNT_ORANGE)),
        ]),
        Line::from(Span::styled(
            "Adaptive Runtime for Undocumented API Drift & Recovery",
            muted,
        )),
        Line::from(vec![
            Span::styled(format!("{spin} Live Runtime"), bold(BURNT_ORANGE)),
            Span::styled(pulse, bold(BURNT_ORANGE)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("Endpoints: ", muted),
            Span::styled(state.endpoints.len().to_string(), bold(INFO_SKY)),
            Span::styled("   Graph: ", muted),
            Span::styled(
                format!("{}N / {}E", state.nodes.len(), state.edges.len()),
                bold(INFO_SKY),
            ),
        ]),
        Line::from(vec![
            Span::styled("Adapters:  ", muted),
            Span::styled(format!("{active_adapters} active"), bold(HEALTHY_GREEN)),
            Span::styled("   Audit: ", muted),
            if state.audit_chain_ok {
                Span::styled("VERIFIED", bold(HEALTHY_GREEN))
            } else {
                Span::styled("BROKEN", bold(CRIT_RED))
            },
        ]),
        Line::from(""),
        Line::from(Span::styled("Quick Commands:", bold(WARM_WHITE))),
        Line::from(Span::styled(
            "  [Enter] Launch Control Plane   [q] Quit",
            muted,
        )),
        Line::from(Span::styled(
            "  [1-8]   Switch Views           [o] Observe API",
            muted,
        )),
        Line::from(Span::styled(
            "  [d]     Drift Diff             [i] Impact Analysis",
            muted,
        )),
        Line::from(""),
        Line::from(Span::styled(
            format!("{spin} Press [Enter] to continue..."),
            bold(BURNT_ORANGE),
        )),
    ];
    frame.render_widget(
        Paragraph::new(right_lines)
            .block(
                Block::default()
                    .borders(Borders::LEFT)
                    .border_style(Style::default().fg(Color::Rgb(63, 67, 78))),
            )
            .wrap(Wrap { trim: false }),
        cols_split[1],
    );
}

fn render_header(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let ep_label = state
        .selected_endpoint()
        .map(|e| format!("{} ({:?} {})", e.endpoint_id.0, e.method, e.path_template))
        .unwrap_or_else(|| "none".to_string());
    let audit_span = if state.audit_chain_ok {
        Span::styled(
            "● AUDIT OK",
            Style::default()
                .fg(HEALTHY_GREEN)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            "● AUDIT BROKEN",
            Style::default().fg(CRIT_RED).add_modifier(Modifier::BOLD),
        )
    };
    let spin = claude_spinner(state.tick);
    let pulse_dot = if state.tick.is_multiple_of(4) {
        "◉"
    } else {
        "●"
    };
    let line = Line::from(vec![
        Span::styled(
            format!(" {spin} "),
            Style::default()
                .fg(BURNT_ORANGE)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "APIResilience-X",
            Style::default().fg(WARM_WHITE).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  │  Endpoint: ", Style::default().fg(MUTED_GREY)),
        Span::styled(
            ep_label,
            Style::default().fg(INFO_SKY).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  │  ", Style::default().fg(MUTED_GREY)),
        audit_span,
        Span::styled(
            format!("  │  {pulse_dot} LIVE"),
            Style::default().fg(BURNT_ORANGE),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(line).block(panel_block("Control Plane")),
        area,
    );
}

fn render_tabs(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let titles: Vec<Line<'_>> = TuiTab::ALL
        .iter()
        .map(|t| Line::from(Span::raw(t.label())))
        .collect();
    let tabs = Tabs::new(titles)
        .block(panel_block("Views ([1-8] / Tab)"))
        .select(state.active_tab as usize)
        .style(Style::default().fg(MUTED_GREY))
        .highlight_style(
            Style::default()
                .fg(BURNT_ORANGE)
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        );
    frame.render_widget(tabs, area);
}

fn render_overview(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let vsplit = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(54), Constraint::Percentage(46)])
        .split(area);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(vsplit[0]);

    let active_adapters = state
        .adapters
        .iter()
        .filter(|a| a.lifecycle_state == AdapterLifecycleState::Active)
        .count();
    let kpis = vec![
        Line::from(vec![
            Span::styled("Endpoints: ", Style::default().fg(MUTED_GREY)),
            Span::styled(
                state.endpoints.len().to_string(),
                Style::default().fg(WARM_WHITE).add_modifier(Modifier::BOLD),
            ),
            Span::styled("   Graph: ", Style::default().fg(MUTED_GREY)),
            Span::styled(
                format!("{}N / {}E", state.nodes.len(), state.edges.len()),
                Style::default().fg(INFO_SKY),
            ),
        ]),
        Line::from(vec![
            Span::styled("Impact Runs: ", Style::default().fg(MUTED_GREY)),
            Span::styled(
                state.impact_runs.len().to_string(),
                Style::default().fg(WARM_WHITE),
            ),
            Span::styled("   Adapters: ", Style::default().fg(MUTED_GREY)),
            Span::styled(
                format!("{active_adapters}/{} ACTIVE", state.adapters.len()),
                Style::default().fg(HEALTHY_GREEN),
            ),
        ]),
        Line::from(vec![
            Span::styled("Audit Chain: ", Style::default().fg(MUTED_GREY)),
            Span::styled(
                if state.audit_chain_ok {
                    "VERIFIED"
                } else {
                    "BROKEN"
                },
                Style::default()
                    .fg(if state.audit_chain_ok {
                        HEALTHY_GREEN
                    } else {
                        CRIT_RED
                    })
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from({
            let active_stage = (state.tick / 3) % 4;
            let arrow = |idx: u64| {
                if active_stage == idx {
                    Span::styled(
                        "─●▶",
                        Style::default()
                            .fg(BURNT_ORANGE)
                            .add_modifier(Modifier::BOLD),
                    )
                } else {
                    Span::styled("──▶", Style::default().fg(MUTED_GREY))
                }
            };
            vec![
                Span::styled("[1.Observe]", Style::default().fg(INFO_SKY)),
                arrow(0),
                Span::styled("[2.Drift]", Style::default().fg(WARN_YELLOW)),
                arrow(1),
                Span::styled("[3.Impact]", Style::default().fg(BURNT_ORANGE)),
                arrow(2),
                Span::styled("[4.Recover]", Style::default().fg(HEALTHY_GREEN)),
            ]
        }),
    ];
    frame.render_widget(
        Paragraph::new(kpis)
            .wrap(Wrap { trim: true })
            .block(panel_block("Workspace Summary & Pipeline")),
        cols[0],
    );

    let rows: Vec<Row<'_>> = state
        .sims
        .iter()
        .map(|s| {
            let status_style = if s.online {
                Style::default().fg(HEALTHY_GREEN)
            } else {
                Style::default().fg(CRIT_RED)
            };
            let scen_style = if s.scenario == "baseline" {
                Style::default().fg(MUTED_GREY)
            } else {
                Style::default()
                    .fg(WARN_YELLOW)
                    .add_modifier(Modifier::BOLD)
            };
            Row::new(vec![
                Cell::from(s.label.clone()),
                Cell::from(if s.online { "ONLINE" } else { "OFFLINE" }).style(status_style),
                Cell::from(s.scenario.clone()).style(scen_style),
            ])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Percentage(36),
            Constraint::Percentage(20),
            Constraint::Percentage(44),
        ],
    )
    .header(
        Row::new(["Service", "Health", "Scenario"])
            .style(Style::default().fg(MUTED_GREY).add_modifier(Modifier::BOLD)),
    )
    .block(panel_block("Live Simulator Health"));
    frame.render_widget(table, cols[1]);

    // Bottom visual telemetry row: Latency Sparkline + Blast-Radius Gauge + HTTP Status BarChart
    let charts = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(38),
            Constraint::Percentage(30),
            Constraint::Percentage(32),
        ])
        .split(vsplit[1]);

    let lat_data: Vec<u64> = state
        .observations
        .iter()
        .take(24)
        .rev()
        .map(|o| o.latency_ms.max(1))
        .collect();
    let spark_title = if lat_data.is_empty() {
        "Latency Sparkline (no samples)".to_string()
    } else {
        let avg = lat_data.iter().sum::<u64>() / lat_data.len() as u64;
        format!("Latency Trend (avg {avg}ms)")
    };
    let spark = Sparkline::default()
        .block(panel_block(&spark_title))
        .data(&lat_data)
        .style(Style::default().fg(BURNT_ORANGE).bg(SURFACE_BG));
    frame.render_widget(spark, charts[0]);

    let (score, blast) = state
        .impact_runs
        .first()
        .map(|r| {
            (
                r.overall_impact_score.clamp(0, 100) as u16,
                r.blast_radius_count,
            )
        })
        .unwrap_or((0, 0));
    let gauge_color = if score >= 50 {
        CRIT_RED
    } else if score >= 25 {
        WARN_YELLOW
    } else {
        HEALTHY_GREEN
    };
    let gauge = Gauge::default()
        .block(panel_block("Latest Blast-Radius Risk"))
        .gauge_style(Style::default().fg(gauge_color).bg(GRAPHITE_BG))
        .percent(score)
        .label(format!("{score}/100 ({blast} node(s))"));
    frame.render_widget(gauge, charts[1]);

    let ok_2xx = state
        .observations
        .iter()
        .filter(|o| matches!(o.status_code, Some(c) if (200..400).contains(&c)))
        .count() as u64;
    let err_429 = state
        .observations
        .iter()
        .filter(|o| o.status_code == Some(429))
        .count() as u64;
    let err_other = (state.observations.len() as u64).saturating_sub(ok_2xx + err_429);
    let status_bars = BarChart::default()
        .block(panel_block("HTTP Status Breakdown"))
        .bar_width(6)
        .bar_gap(3)
        .data(
            BarGroup::default().bars(&[
                Bar::default()
                    .value(ok_2xx)
                    .label(Line::from("2xx"))
                    .style(Style::default().fg(HEALTHY_GREEN)),
                Bar::default()
                    .value(err_429)
                    .label(Line::from("429"))
                    .style(Style::default().fg(WARN_YELLOW)),
                Bar::default()
                    .value(err_other)
                    .label(Line::from("Err"))
                    .style(Style::default().fg(CRIT_RED)),
            ]),
        );
    frame.render_widget(status_bars, charts[2]);
}

fn render_endpoints(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(area);

    let ep_rows: Vec<Row<'_>> = state
        .endpoints
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let style = if i == state.selected_ep_idx {
                Style::default()
                    .fg(BURNT_ORANGE)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(WARM_WHITE)
            };
            Row::new(vec![
                Cell::from(e.endpoint_id.0.clone()),
                Cell::from(format!("{:?} {}", e.method, e.path_template)),
            ])
            .style(style)
        })
        .collect();
    let ep_table = Table::new(
        ep_rows,
        [Constraint::Percentage(42), Constraint::Percentage(58)],
    )
    .header(Row::new(["ID (j/k)", "Method & Path"]).style(Style::default().fg(MUTED_GREY)))
    .block(panel_block(
        "Registered Endpoints ([n] New · [o] Observe · [f] Fingerprint)",
    ));
    frame.render_widget(ep_table, cols[0]);

    let obs_rows: Vec<Row<'_>> = state
        .observations
        .iter()
        .map(|o| {
            Row::new(vec![
                Cell::from(o.observation_id.clone()),
                Cell::from(
                    o.status_code
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "-".into()),
                ),
                Cell::from(format!("{:?}", o.outcome)),
                Cell::from(format!("{}ms", o.latency_ms)),
            ])
        })
        .collect();
    let obs_table = Table::new(
        obs_rows,
        [
            Constraint::Percentage(34),
            Constraint::Percentage(16),
            Constraint::Percentage(30),
            Constraint::Percentage(20),
        ],
    )
    .header(
        Row::new(["Observation", "HTTP", "Outcome", "Latency"])
            .style(Style::default().fg(MUTED_GREY)),
    )
    .block(panel_block("Recent Observations ([o] Observe Now)"));
    frame.render_widget(obs_table, cols[1]);
}

fn render_drift(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let Some(rpt) = &state.drift_report else {
        frame.render_widget(
            Paragraph::new("Press [d] to run Behavioural Drift Diff on the selected endpoint.")
                .block(panel_block("Drift Intelligence")),
            area,
        );
        return;
    };

    let rows: Vec<Row<'_>> = rpt
        .explanations
        .iter()
        .map(|ex| {
            Row::new(vec![
                Cell::from(ex.event.json_pointer.clone()),
                Cell::from(format!("{:?}", ex.event.drift_kind)),
                Cell::from(format!("{:?}", ex.classification)),
                Cell::from(ex.rationale.clone()),
            ])
        })
        .collect();
    let title = format!(
        "Drift Intelligence ({:?} {}/100)",
        rpt.verdict.classification, rpt.verdict.impact_score
    );
    let table = Table::new(
        rows,
        [
            Constraint::Percentage(20),
            Constraint::Percentage(22),
            Constraint::Percentage(18),
            Constraint::Percentage(40),
        ],
    )
    .header(
        Row::new(["Pointer", "Kind", "Class", "Rationale"]).style(Style::default().fg(MUTED_GREY)),
    )
    .block(panel_block(&title));
    frame.render_widget(table, area);
}

fn render_dependencies(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let vsplit = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(7), Constraint::Min(6)])
        .split(area);

    let flow_lines: Vec<Line<'_>> = if state.edges.is_empty() {
        vec![Line::from(Span::styled(
            "  No directed dependency edges registered yet.",
            Style::default().fg(MUTED_GREY),
        ))]
    } else {
        state
            .edges
            .iter()
            .take(5)
            .map(|e| {
                let ptr = e.field_pointer.as_deref().unwrap_or("*");
                Line::from(vec![
                    Span::styled("  [", Style::default().fg(MUTED_GREY)),
                    Span::styled(
                        e.from_node_id.clone(),
                        Style::default().fg(INFO_SKY).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("] ──(", Style::default().fg(MUTED_GREY)),
                    Span::styled(
                        format!("{:?} {ptr}", e.relation),
                        Style::default().fg(BURNT_ORANGE),
                    ),
                    Span::styled(")──▶ [", Style::default().fg(MUTED_GREY)),
                    Span::styled(
                        e.to_node_id.clone(),
                        Style::default()
                            .fg(HEALTHY_GREEN)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("]", Style::default().fg(MUTED_GREY)),
                ])
            })
            .collect()
    };
    frame.render_widget(
        Paragraph::new(flow_lines).block(panel_block("Directed Topology Map")),
        vsplit[0],
    );

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(46), Constraint::Percentage(54)])
        .split(vsplit[1]);

    let node_rows: Vec<Row<'_>> = state
        .nodes
        .iter()
        .map(|n| {
            Row::new(vec![
                Cell::from(n.node_id.clone()),
                Cell::from(format!("{:?}", n.kind)),
                Cell::from(format!("{:?}", n.criticality)),
            ])
        })
        .collect();
    let node_table = Table::new(
        node_rows,
        [
            Constraint::Percentage(38),
            Constraint::Percentage(42),
            Constraint::Percentage(20),
        ],
    )
    .header(Row::new(["Node", "Kind", "Crit"]).style(Style::default().fg(MUTED_GREY)))
    .block(panel_block("Dependency Nodes"));
    frame.render_widget(node_table, cols[0]);

    let edge_rows: Vec<Row<'_>> = state
        .edges
        .iter()
        .map(|e| {
            Row::new(vec![
                Cell::from(format!("{} -> {}", e.from_node_id, e.to_node_id)),
                Cell::from(e.field_pointer.clone().unwrap_or_else(|| "*".to_string())),
                Cell::from(format!("{:?}", e.evidence_kind)),
            ])
        })
        .collect();
    let edge_table = Table::new(
        edge_rows,
        [
            Constraint::Percentage(44),
            Constraint::Percentage(24),
            Constraint::Percentage(32),
        ],
    )
    .header(
        Row::new(["Directed Edge", "Pointer", "Evidence"]).style(Style::default().fg(MUTED_GREY)),
    )
    .block(panel_block("Dependency Edges"));
    frame.render_widget(edge_table, cols[1]);
}

fn render_impact(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let Some(run) = state.impact_runs.first() else {
        frame.render_widget(
            Paragraph::new("No impact runs recorded. Press [i] to run Impact Analysis.")
                .block(panel_block("Impact Analysis")),
            area,
        );
        return;
    };
    let vsplit = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(6), Constraint::Min(6)])
        .split(area);
    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(vsplit[0]);

    let score = run.overall_impact_score.clamp(0, 100) as u16;
    let gauge_col = if score >= 50 {
        CRIT_RED
    } else if score >= 25 {
        WARN_YELLOW
    } else {
        HEALTHY_GREEN
    };
    let gauge = Gauge::default()
        .block(panel_block("Latest Impact Score"))
        .gauge_style(Style::default().fg(gauge_col).bg(GRAPHITE_BG))
        .percent(score)
        .label(format!("{score}/100 · blast={}", run.blast_radius_count));
    frame.render_widget(gauge, top_cols[0]);

    let bars: Vec<Bar<'_>> = state
        .impact_runs
        .iter()
        .take(6)
        .rev()
        .enumerate()
        .map(|(idx, r)| {
            let s = r.overall_impact_score.clamp(0, 100) as u64;
            let col = if s >= 50 {
                CRIT_RED
            } else if s >= 25 {
                WARN_YELLOW
            } else {
                HEALTHY_GREEN
            };
            Bar::default()
                .value(s)
                .label(Line::from(format!("R{}", idx + 1)))
                .style(Style::default().fg(col))
        })
        .collect();
    let bar_chart = BarChart::default()
        .block(panel_block("Recent Impact Runs (0-100)"))
        .bar_width(4)
        .bar_gap(2)
        .max(100)
        .data(BarGroup::default().bars(&bars));
    frame.render_widget(bar_chart, top_cols[1]);

    let rows: Vec<Row<'_>> = run
        .findings
        .iter()
        .map(|f| {
            Row::new(vec![
                Cell::from(f.node_id.clone()),
                Cell::from(f.hop_distance.to_string()),
                Cell::from(format!("{:?}", f.protection_status)),
                Cell::from(format!(
                    "{} -> {}",
                    f.raw_impact_score, f.residual_impact_score
                )),
                Cell::from(f.rationale.clone()),
            ])
        })
        .collect();
    let title = format!(
        "Impact Analysis ({} · score={}/100 · blast={})",
        run.run_id, run.overall_impact_score, run.blast_radius_count
    );
    let table = Table::new(
        rows,
        [
            Constraint::Percentage(20),
            Constraint::Percentage(8),
            Constraint::Percentage(22),
            Constraint::Percentage(14),
            Constraint::Percentage(36),
        ],
    )
    .header(
        Row::new(["Node", "Hop", "Protection", "Score", "Rationale"])
            .style(Style::default().fg(MUTED_GREY)),
    )
    .block(panel_block(&title));
    frame.render_widget(table, vsplit[1]);
}

fn render_adapters(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let rows_split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Percentage(55),
            Constraint::Percentage(35),
        ])
        .split(area);

    let current_lc = state
        .adapters
        .get(state.selected_adapter_idx)
        .map(|a| a.lifecycle_state);
    let step_style = |active: bool| {
        if active {
            Style::default()
                .fg(BURNT_ORANGE)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(MUTED_GREY)
        }
    };
    let spin = claude_spinner(state.tick);
    let stepper = Line::from(vec![
        Span::styled(format!("  {spin} "), Style::default().fg(BURNT_ORANGE)),
        Span::styled(
            "[1.Propose]",
            step_style(matches!(current_lc, Some(AdapterLifecycleState::Proposed))),
        ),
        Span::styled("─▶", Style::default().fg(MUTED_GREY)),
        Span::styled(
            "[2.Validate]",
            step_style(matches!(current_lc, Some(AdapterLifecycleState::Validated))),
        ),
        Span::styled("─▶", Style::default().fg(MUTED_GREY)),
        Span::styled(
            "[3.Awaiting]",
            step_style(matches!(
                current_lc,
                Some(AdapterLifecycleState::AwaitingApproval)
            )),
        ),
        Span::styled("─▶", Style::default().fg(MUTED_GREY)),
        Span::styled(
            "[4.Approve]",
            step_style(matches!(current_lc, Some(AdapterLifecycleState::Approved))),
        ),
        Span::styled("─▶", Style::default().fg(MUTED_GREY)),
        Span::styled(
            "[5.Active]",
            step_style(matches!(current_lc, Some(AdapterLifecycleState::Active))),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(stepper).block(panel_block("6-Stage Recovery Pipeline")),
        rows_split[0],
    );

    let adp_rows: Vec<Row<'_>> = state
        .adapters
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let style = if i == state.selected_adapter_idx {
                Style::default()
                    .fg(BURNT_ORANGE)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(WARM_WHITE)
            };
            Row::new(vec![
                Cell::from(format!("{} (v{})", a.spec.adapter_id.0, a.version)),
                Cell::from(format!("{:?}", a.lifecycle_state)),
                Cell::from(format!("{:?}", a.safety_class)),
                Cell::from(format!("{:?}", a.spec.validation_status)),
            ])
            .style(style)
        })
        .collect();
    let adp_table = Table::new(
        adp_rows,
        [
            Constraint::Percentage(36),
            Constraint::Percentage(22),
            Constraint::Percentage(22),
            Constraint::Percentage(20),
        ],
    )
    .header(
        Row::new(["Adapter (j/k)", "Lifecycle", "Safety", "Validation"])
            .style(Style::default().fg(MUTED_GREY)),
    )
    .block(panel_block(
        "Adapters ([p] Propose · [v] Validate · [y] Apply)",
    ));
    frame.render_widget(adp_table, rows_split[1]);

    let preview = state
        .recovery_preview
        .as_deref()
        .unwrap_or("Press [y] on an endpoint with an ACTIVE adapter to preview recovered JSON.");
    frame.render_widget(
        Paragraph::new(preview)
            .block(panel_block("Recovery Verification Preview"))
            .wrap(Wrap { trim: false }),
        rows_split[2],
    );
}

fn render_audit(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(area);

    let aud_rows: Vec<Row<'_>> = state
        .audit_entries
        .iter()
        .map(|e| {
            Row::new(vec![
                Cell::from(format!("#{}", e.seq_no)),
                Cell::from(e.action.clone()),
                Cell::from(e.actor.clone()),
                Cell::from(e.resource_id.clone()),
            ])
        })
        .collect();
    let aud_table = Table::new(
        aud_rows,
        [
            Constraint::Percentage(12),
            Constraint::Percentage(30),
            Constraint::Percentage(22),
            Constraint::Percentage(36),
        ],
    )
    .header(Row::new(["Seq", "Action", "Actor", "Resource"]).style(Style::default().fg(MUTED_GREY)))
    .block(panel_block("Hash-Chained Audit Log"));
    frame.render_widget(aud_table, cols[0]);

    let out_rows: Vec<Row<'_>> = state
        .outbox
        .iter()
        .map(|o| {
            Row::new(vec![
                Cell::from(o.outbox_id.clone()),
                Cell::from(o.status.clone()),
                Cell::from(o.attempts.to_string()),
            ])
        })
        .collect();
    let out_table = Table::new(
        out_rows,
        [
            Constraint::Percentage(46),
            Constraint::Percentage(34),
            Constraint::Percentage(20),
        ],
    )
    .header(Row::new(["Outbox ID", "Status", "Tries"]).style(Style::default().fg(MUTED_GREY)))
    .block(panel_block("Transactional Outbox"));
    frame.render_widget(out_table, cols[1]);
}

fn render_help(frame: &mut Frame<'_>, area: Rect) {
    let lines = vec![
        Line::from(Span::styled(
            "Keyboard Controls",
            Style::default()
                .fg(BURNT_ORANGE)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("  1 - 8 / Tab / Left-Right : Switch workspace views"),
        Line::from("  j / k / Up / Down        : Select endpoint or adapter row"),
        Line::from("  r                        : Refresh SQLite, audit & simulator health"),
        Line::from("  n                        : Register a new upstream API endpoint"),
        Line::from(
            "  o / f                    : Observe selected endpoint / Build baseline fingerprint",
        ),
        Line::from("  d                        : Compute Behavioural Drift Diff"),
        Line::from("  i                        : Run Adapter-Aware Impact Analysis"),
        Line::from(
            "  p / v / y                : Propose adapter / Validate AST / Apply active adapter",
        ),
        Line::from("  q / Esc                  : Exit TUI cleanly"),
        Line::from(""),
        Line::from(Span::styled(
            "Safety Notice: Approve & Activate remain explicit CLI/Web human-confirmed operations.",
            Style::default().fg(INFO_SKY),
        )),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .block(panel_block("Contextual Help"))
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn render_footer(frame: &mut Frame<'_>, area: Rect, state: &TuiState) {
    let color = if state.status_is_err {
        CRIT_RED
    } else {
        HEALTHY_GREEN
    };
    let spin = claude_spinner(state.tick);
    let line = Line::from(vec![
        Span::styled(
            format!(" {spin} Status: "),
            Style::default().fg(BURNT_ORANGE),
        ),
        Span::styled(state.status_line.clone(), Style::default().fg(color)),
    ]);
    frame.render_widget(Paragraph::new(line).block(panel_block("Command Bar")), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    #[test]
    fn tui_renders_all_tabs_and_handles_small_resize_safely() {
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).expect("terminal");
        let mut state = TuiState::default();

        terminal
            .draw(|f| render_ui(f, &state))
            .expect("draw splash");
        state.show_splash = false;

        for tab in TuiTab::ALL {
            state.active_tab = tab;
            terminal.draw(|f| render_ui(f, &state)).expect("draw tab");
        }

        let tiny = TestBackend::new(30, 8);
        let mut tiny_term = Terminal::new(tiny).expect("tiny terminal");
        tiny_term.draw(|f| render_ui(f, &state)).expect("draw tiny");

        state.active_tab = TuiTab::Endpoints;
        state.endpoint_modal.open = true;
        state.endpoint_modal.error = Some("test validation error".to_string());
        terminal
            .draw(|f| render_ui(f, &state))
            .expect("draw new endpoint modal");
    }
}
