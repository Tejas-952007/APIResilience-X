//! `arx` CLI entrypoint for APIResilience-X (Phase 1 + Phase 2).

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Args, Parser, Subcommand};

use arx_adapter::{
    validate_adapter_spec, AdapterSynthesizer, RegressionEngine, RestrictedTransformInterpreter,
};
use arx_cli::simulator::{
    customer_router, inventory_router, payment_router, serve_simulator, SimScenario,
    SimServiceState,
};
use arx_cli::{bootstrap_storage, init_tracing, serve_until_with_config, AppState};
use arx_core::{
    AccessMode, AdapterId, AdapterLifecycleState, AdapterSafetyClass, AdapterSandbox, ApiEndpoint,
    ArxConfig, AuditEntryInput, AuditSink, Clock, CriticalityTier, DependencyEdge,
    DependencyEntityKind, DependencyEvidenceKind, DependencyNode, DependencyRelation, EndpointId,
    HttpMethod, HttpTransport, LogFormat, ProbeRequest, SandboxLimits, StateStore, SystemClock,
};
use arx_drift::{BehaviouralDriftEngine, FingerprintBuilder, ImpactAnalysisEngine};
use arx_probe::{ApiObserver, BoundedHttpClient};
use arx_store::SqliteStore;

#[derive(Debug, Parser)]
#[command(
    name = "arx",
    version,
    about = "APIResilience-X — Adaptive runtime for detecting and recovering from API changes"
)]
struct Cli {
    /// Path to SQLite database file.
    #[arg(long, env = "ARX_DB_PATH", default_value = "data/arx.db")]
    db_path: PathBuf,

    /// Directory for append-only audit logs.
    #[arg(long, env = "ARX_AUDIT_DIR", default_value = "audit")]
    audit_dir: PathBuf,

    /// Log output format (pretty or json).
    #[arg(long, env = "ARX_LOG_FORMAT", default_value = "pretty")]
    log_format: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run SQLite migrations and exit.
    Migrate,
    /// Check SQLite connectivity and migration status.
    Health,
    /// Start the HTTP health and control server.
    Serve {
        /// Socket address to bind.
        #[arg(long, env = "ARX_LISTEN_ADDR", default_value = "127.0.0.1:8080")]
        listen: SocketAddr,
        /// Explicitly allow plaintext HTTP against local/loopback addresses for simulator demos.
        #[arg(long, default_value_t = false)]
        allow_local_http: bool,
    },
    /// Manage the simulated external API dependency environment.
    Sim(SimCommand),
    /// Register or manage monitored API endpoints.
    Endpoint(EndpointCommand),
    /// Execute a real HTTP observation against a registered endpoint.
    Observe {
        /// Endpoint ID to observe.
        #[arg(long)]
        endpoint_id: String,
        /// Allow `http://` targeting localhost/127.0.0.1 for local simulator testing.
        #[arg(long, default_value_t = false)]
        allow_local_http: bool,
    },
    /// Query persisted API observations.
    Observations(ObservationsCommand),
    /// Build and persist a BehaviourFingerprint from stored observations.
    Fingerprint {
        /// Endpoint ID to fingerprint.
        #[arg(long)]
        endpoint_id: String,
        /// Maximum recent observations to aggregate.
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Compare recent observations against the latest stored baseline fingerprint.
    Diff {
        /// Endpoint ID to analyze.
        #[arg(long)]
        endpoint_id: String,
        /// Number of recent observations to form the candidate fingerprint.
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// Manage safe adapter synthesis, validation, approval, activation, and rollback.
    Adapter(AdapterCommand),
    /// Manage the persistent Dependency Intelligence Graph.
    Dependency(DependencyCommand),
    /// Run and inspect adapter-aware Dependency Impact Analysis.
    Impact(ImpactCommand),
    /// Launch the interactive Ratatui terminal control plane.
    Tui {
        /// Explicitly allow plaintext HTTP against local/loopback addresses.
        #[arg(long, default_value_t = false)]
        allow_local_http: bool,
        /// Customer simulator base URL for live health probing.
        #[arg(long, default_value = "http://127.0.0.1:9101")]
        sim_customer_url: String,
        /// Payment simulator base URL for live health probing.
        #[arg(long, default_value = "http://127.0.0.1:9102")]
        sim_payment_url: String,
        /// Inventory simulator base URL for live health probing.
        #[arg(long, default_value = "http://127.0.0.1:9103")]
        sim_inventory_url: String,
    },
}

#[derive(Debug, Args)]
struct DependencyCommand {
    #[command(subcommand)]
    action: DependencyAction,
}

#[derive(Debug, Subcommand)]
enum DependencyAction {
    /// Register a dependency node or edge.
    Register(DependencyRegisterCommand),
    /// List dependency nodes (optionally filtered by endpoint ID).
    List {
        #[arg(long)]
        endpoint_id: Option<String>,
    },
    /// Inspect a dependency node and its incoming/outgoing edges.
    Inspect {
        #[arg(long)]
        id: String,
    },
    /// Export the full dependency graph (nodes and edges).
    Graph,
}

#[derive(Debug, Args)]
struct DependencyRegisterCommand {
    #[command(subcommand)]
    target: DependencyRegisterTarget,
}

#[derive(Debug, Subcommand)]
enum DependencyRegisterTarget {
    /// Register or update a dependency graph node.
    Node {
        #[arg(long)]
        id: String,
        #[arg(long)]
        kind: String,
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "P1")]
        criticality: String,
        #[arg(long)]
        endpoint_id: Option<String>,
    },
    /// Register or update a directed dependency edge with provenance.
    Edge {
        #[arg(long)]
        id: String,
        #[arg(long)]
        from: String,
        #[arg(long)]
        to: String,
        #[arg(long)]
        relation: String,
        #[arg(long)]
        pointer: Option<String>,
        #[arg(long, default_value = "EXPLICIT_REGISTRATION")]
        evidence: String,
        #[arg(long)]
        evidence_ref: Option<String>,
        #[arg(long, default_value_t = 1.0)]
        confidence: f64,
        #[arg(long)]
        note: Option<String>,
    },
}

#[derive(Debug, Args)]
struct ImpactCommand {
    #[command(subcommand)]
    action: ImpactAction,
}

#[derive(Debug, Subcommand)]
enum ImpactAction {
    /// Analyze downstream dependency impact of observed drift on an endpoint.
    Analyze {
        #[arg(long)]
        endpoint_id: String,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// Inspect a persisted impact analysis run by ID.
    Inspect {
        #[arg(long)]
        id: String,
    },
    /// List historical impact analysis runs.
    History {
        #[arg(long)]
        endpoint_id: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Deterministically reproduce a historical impact run from its immutable snapshot.
    Reproduce {
        #[arg(long)]
        id: String,
    },
}

#[derive(Debug, Args)]
struct AdapterCommand {
    #[command(subcommand)]
    action: AdapterAction,
}

#[derive(Debug, Subcommand)]
enum AdapterAction {
    /// Propose a pure-data adapter from stored baseline fingerprint vs recent observations.
    Propose {
        #[arg(long)]
        endpoint_id: String,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// Inspect an adapter proposal by ID.
    Inspect {
        #[arg(long)]
        id: String,
    },
    /// Validate an adapter proposal's TransformOp AST.
    Validate {
        #[arg(long)]
        id: String,
    },
    /// Run regression tests against an adapter proposal.
    Regress {
        #[arg(long)]
        id: String,
        /// Optional path to explicit consumer JSON Schema file.
        #[arg(long)]
        schema: Option<PathBuf>,
    },
    /// Explicitly approve a validated adapter proposal.
    Approve {
        #[arg(long)]
        id: String,
        #[arg(long)]
        actor: String,
        #[arg(long)]
        note: Option<String>,
    },
    /// Reject an adapter proposal.
    Reject {
        #[arg(long)]
        id: String,
        #[arg(long)]
        actor: String,
        #[arg(long)]
        note: Option<String>,
    },
    /// Activate an approved adapter proposal.
    Activate {
        #[arg(long)]
        id: String,
        #[arg(long, default_value = "operator")]
        actor: String,
    },
    /// Roll back the currently active adapter for an endpoint.
    Rollback {
        #[arg(long)]
        endpoint_id: String,
        #[arg(long)]
        actor: String,
        #[arg(long, default_value = "operator_rollback")]
        reason: String,
    },
    /// View append-only adapter lifecycle history for an endpoint.
    History {
        #[arg(long)]
        endpoint_id: String,
    },
    /// Apply the active adapter to a JSON payload (stdin or --json) for verification.
    Apply {
        #[arg(long)]
        endpoint_id: String,
        #[arg(long)]
        json: String,
    },
}

#[derive(Debug, Args)]
struct SimCommand {
    #[command(subcommand)]
    action: SimAction,
}

#[derive(Debug, Subcommand)]
enum SimAction {
    /// Start Customer, Payment, and Inventory simulated HTTP services.
    Start {
        #[arg(long, default_value = "127.0.0.1:9101")]
        customer_addr: SocketAddr,
        #[arg(long, default_value = "127.0.0.1:9102")]
        payment_addr: SocketAddr,
        #[arg(long, default_value = "127.0.0.1:9103")]
        inventory_addr: SocketAddr,
        #[arg(long, default_value = "baseline")]
        scenario: String,
    },
    /// Check `/healthz` of all three simulated services.
    Health {
        #[arg(long, default_value = "http://127.0.0.1:9101")]
        customer_url: String,
        #[arg(long, default_value = "http://127.0.0.1:9102")]
        payment_url: String,
        #[arg(long, default_value = "http://127.0.0.1:9103")]
        inventory_url: String,
    },
}

#[derive(Debug, Args)]
struct EndpointCommand {
    #[command(subcommand)]
    action: EndpointAction,
}

#[derive(Debug, Subcommand)]
enum EndpointAction {
    /// Register or update an upstream API endpoint in SQLite.
    Register {
        #[arg(long)]
        id: String,
        #[arg(long)]
        service: String,
        #[arg(long, default_value = "GET")]
        method: String,
        #[arg(long)]
        path: String,
        #[arg(long)]
        base_url: String,
        #[arg(long)]
        auth_profile: Option<String>,
    },
}

#[derive(Debug, Args)]
struct ObservationsCommand {
    #[command(subcommand)]
    action: ObservationsAction,
}

#[derive(Debug, Subcommand)]
enum ObservationsAction {
    /// List recent persisted observations.
    List {
        #[arg(long)]
        endpoint_id: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Inspect a single observation record by ID as JSON.
    Inspect {
        #[arg(long)]
        id: String,
    },
}

async fn wait_for_shutdown_signal() {
    #[cfg(unix)]
    {
        let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = sigterm.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
    tracing::info!("shutdown signal received");
}

fn parse_http_method(raw: &str) -> Result<HttpMethod, String> {
    match raw.to_ascii_uppercase().as_str() {
        "GET" => Ok(HttpMethod::Get),
        "POST" => Ok(HttpMethod::Post),
        "PUT" => Ok(HttpMethod::Put),
        "PATCH" => Ok(HttpMethod::Patch),
        "DELETE" => Ok(HttpMethod::Delete),
        "HEAD" => Ok(HttpMethod::Head),
        "OPTIONS" => Ok(HttpMethod::Options),
        other => Err(format!("unsupported HTTP method '{other}'")),
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let log_format = match cli.log_format.to_ascii_lowercase().as_str() {
        "json" => LogFormat::Json,
        _ => LogFormat::Pretty,
    };
    init_tracing(log_format);

    let mut cfg = ArxConfig {
        db_path: cli.db_path,
        audit_dir: cli.audit_dir,
        log_format,
        ..ArxConfig::default()
    };

    match cli.command {
        Commands::Migrate => match SqliteStore::open(&cfg.db_path).and_then(|s| s.migrate()) {
            Ok(applied) => {
                tracing::info!(applied, "migrations complete");
                ExitCode::SUCCESS
            }
            Err(err) => {
                tracing::error!(error = %err, "migration failed");
                ExitCode::FAILURE
            }
        },
        Commands::Health => match SqliteStore::open(&cfg.db_path).and_then(|s| s.health_check()) {
            Ok(()) => {
                println!(r#"{{"status":"ok","sqlite":"ok"}}"#);
                ExitCode::SUCCESS
            }
            Err(err) => {
                tracing::error!(error = %err, "health check failed");
                ExitCode::FAILURE
            }
        },
        Commands::Serve {
            listen,
            allow_local_http,
        } => {
            cfg.listen_addr = listen;
            if allow_local_http {
                cfg.allow_insecure_http_local = true;
            }
            let (store, audit) = match bootstrap_storage(&cfg) {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!(error = %err, "bootstrap failed");
                    return ExitCode::FAILURE;
                }
            };
            let state = AppState { store, audit };
            if let Err(err) =
                serve_until_with_config(cfg.listen_addr, state, cfg, wait_for_shutdown_signal())
                    .await
            {
                tracing::error!(error = %err, "server exited with error");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Commands::Tui {
            allow_local_http,
            sim_customer_url,
            sim_payment_url,
            sim_inventory_url,
        } => {
            if allow_local_http {
                cfg.allow_insecure_http_local = true;
            }
            let (store, audit) = match bootstrap_storage(&cfg) {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!(error = %err, "bootstrap failed");
                    return ExitCode::FAILURE;
                }
            };
            let sims = arx_cli::api::SimTargets {
                customer_url: sim_customer_url,
                payment_url: sim_payment_url,
                inventory_url: sim_inventory_url,
            };
            if let Err(err) = arx_cli::tui::run_tui(store, audit, cfg, sims).await {
                tracing::error!(error = %err, "tui exited with error");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Commands::Sim(sim_cmd) => match sim_cmd.action {
            SimAction::Start {
                customer_addr,
                payment_addr,
                inventory_addr,
                scenario,
            } => {
                let parsed = match SimScenario::from_name(&scenario) {
                    Ok(s) => s,
                    Err(e) => {
                        tracing::error!(error = %e, "invalid scenario");
                        return ExitCode::FAILURE;
                    }
                };
                let (tx, rx) = tokio::sync::watch::channel(false);
                let mut rx_c = rx.clone();
                let mut rx_p = rx.clone();
                let mut rx_i = rx;

                let c_bound = serve_simulator(
                    customer_addr,
                    customer_router(SimServiceState::new("customer", parsed)),
                    async move {
                        let _ = rx_c.changed().await;
                    },
                )
                .await;
                let p_bound = serve_simulator(
                    payment_addr,
                    payment_router(SimServiceState::new("payment", parsed)),
                    async move {
                        let _ = rx_p.changed().await;
                    },
                )
                .await;
                let i_bound = serve_simulator(
                    inventory_addr,
                    inventory_router(SimServiceState::new("inventory", parsed)),
                    async move {
                        let _ = rx_i.changed().await;
                    },
                )
                .await;

                match (c_bound, p_bound, i_bound) {
                    (Ok(c), Ok(p), Ok(i)) => {
                        println!(
                            "{}",
                            serde_json::json!({
                                "status": "running",
                                "scenario": parsed,
                                "customer_url": format!("http://{c}"),
                                "payment_url": format!("http://{p}"),
                                "inventory_url": format!("http://{i}"),
                            })
                        );
                        wait_for_shutdown_signal().await;
                        let _ = tx.send(true);
                        ExitCode::SUCCESS
                    }
                    (c, p, i) => {
                        tracing::error!(?c, ?p, ?i, "failed to start simulator services");
                        ExitCode::FAILURE
                    }
                }
            }
            SimAction::Health {
                customer_url,
                payment_url,
                inventory_url,
            } => {
                cfg.allow_insecure_http_local = true;
                let client = match BoundedHttpClient::from_config(&cfg) {
                    Ok(c) => c,
                    Err(e) => {
                        tracing::error!(error = %e, "failed to build client");
                        return ExitCode::FAILURE;
                    }
                };
                let mut results = serde_json::Map::new();
                let mut all_ok = true;
                for (name, base) in [
                    ("customer", customer_url),
                    ("payment", payment_url),
                    ("inventory", inventory_url),
                ] {
                    let url = format!("{}/healthz", base.trim_end_matches('/'));
                    let req = ProbeRequest {
                        url,
                        method: HttpMethod::Get,
                        headers: BTreeMap::new(),
                        body: None,
                    };
                    match client.execute(req).await {
                        Ok(r) if r.status_code == 200 => {
                            let val: serde_json::Value =
                                serde_json::from_slice(&r.body).unwrap_or(serde_json::json!({}));
                            results.insert(name.to_string(), val);
                        }
                        Ok(r) => {
                            all_ok = false;
                            results.insert(
                                name.to_string(),
                                serde_json::json!({"status": "unhealthy", "code": r.status_code}),
                            );
                        }
                        Err(e) => {
                            all_ok = false;
                            results.insert(
                                name.to_string(),
                                serde_json::json!({"status": "unreachable", "error": e.to_string()}),
                            );
                        }
                    }
                }
                println!("{}", serde_json::Value::Object(results));
                if all_ok {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
        },
        Commands::Endpoint(ep_cmd) => match ep_cmd.action {
            EndpointAction::Register {
                id,
                service,
                method,
                path,
                base_url,
                auth_profile,
            } => {
                let parsed_method = match parse_http_method(&method) {
                    Ok(m) => m,
                    Err(e) => {
                        tracing::error!(error = %e, "invalid method");
                        return ExitCode::FAILURE;
                    }
                };
                let (store, _) = match bootstrap_storage(&cfg) {
                    Ok(res) => res,
                    Err(err) => {
                        tracing::error!(error = %err, "bootstrap failed");
                        return ExitCode::FAILURE;
                    }
                };
                let ep = ApiEndpoint {
                    endpoint_id: EndpointId(id.clone()),
                    service_name: service,
                    method: parsed_method,
                    path_template: path,
                    base_url,
                    auth_profile,
                    tags: BTreeMap::new(),
                };
                use arx_core::Clock;
                if let Err(err) = store.upsert_endpoint(&ep, SystemClock.now_utc_ms()) {
                    tracing::error!(error = %err, "failed to register endpoint");
                    return ExitCode::FAILURE;
                }
                println!(
                    "{}",
                    serde_json::json!({"status": "registered", "endpoint_id": id})
                );
                ExitCode::SUCCESS
            }
        },
        Commands::Observe {
            endpoint_id,
            allow_local_http,
        } => {
            cfg.allow_insecure_http_local = allow_local_http;
            let (store, audit) = match bootstrap_storage(&cfg) {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!(error = %err, "bootstrap failed");
                    return ExitCode::FAILURE;
                }
            };
            let ep = match store.get_endpoint(&EndpointId(endpoint_id.clone())) {
                Ok(Some(ep)) => ep,
                Ok(None) => {
                    tracing::error!(%endpoint_id, "endpoint not found");
                    return ExitCode::FAILURE;
                }
                Err(err) => {
                    tracing::error!(error = %err, "failed to load endpoint");
                    return ExitCode::FAILURE;
                }
            };
            let transport = match BoundedHttpClient::from_config(&cfg) {
                Ok(c) => Arc::new(c),
                Err(err) => {
                    tracing::error!(error = %err, "failed to init http client");
                    return ExitCode::FAILURE;
                }
            };
            let observer = ApiObserver::new(
                transport,
                store,
                audit,
                Arc::new(SystemClock),
                cfg.json_max_depth,
            );
            match observer
                .observe(&ep, BTreeMap::new(), None, BTreeMap::new())
                .await
            {
                Ok(obs) => {
                    println!("{}", serde_json::to_string_pretty(&obs).unwrap_or_default());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    tracing::error!(error = %err, "observation failed");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Observations(obs_cmd) => {
            let (store, _) = match bootstrap_storage(&cfg) {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!(error = %err, "bootstrap failed");
                    return ExitCode::FAILURE;
                }
            };
            match obs_cmd.action {
                ObservationsAction::List { endpoint_id, limit } => {
                    let ep = endpoint_id.map(EndpointId);
                    match store.list_observations(ep.as_ref(), limit) {
                        Ok(list) => {
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&list).unwrap_or_default()
                            );
                            ExitCode::SUCCESS
                        }
                        Err(err) => {
                            tracing::error!(error = %err, "failed to list observations");
                            ExitCode::FAILURE
                        }
                    }
                }
                ObservationsAction::Inspect { id } => match store.get_observation(&id) {
                    Ok(Some(obs)) => {
                        println!("{}", serde_json::to_string_pretty(&obs).unwrap_or_default());
                        ExitCode::SUCCESS
                    }
                    Ok(None) => {
                        tracing::error!(observation_id = %id, "observation not found");
                        ExitCode::FAILURE
                    }
                    Err(err) => {
                        tracing::error!(error = %err, "failed to inspect observation");
                        ExitCode::FAILURE
                    }
                },
            }
        }
        Commands::Fingerprint { endpoint_id, limit } => {
            let (store, audit) = match bootstrap_storage(&cfg) {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!(error = %err, "bootstrap failed");
                    return ExitCode::FAILURE;
                }
            };
            let ep = EndpointId(endpoint_id.clone());
            let obs = match store.list_observations(Some(&ep), limit) {
                Ok(o) => o,
                Err(err) => {
                    tracing::error!(error = %err, "failed to load observations");
                    return ExitCode::FAILURE;
                }
            };
            let fp =
                match FingerprintBuilder::from_observations(&ep, &obs, SystemClock.now_utc_ms()) {
                    Ok(fp) => fp,
                    Err(err) => {
                        tracing::error!(error = %err, "failed to build fingerprint");
                        return ExitCode::FAILURE;
                    }
                };
            if let Err(err) = store.save_fingerprint(&fp) {
                tracing::error!(error = %err, "failed to save fingerprint");
                return ExitCode::FAILURE;
            }
            if let Err(e) = audit.append(AuditEntryInput {
                actor: "arx-cli".to_string(),
                action: "FINGERPRINT_BUILT".to_string(),
                resource_id: endpoint_id,
                payload: serde_json::json!({
                    "fingerprint_id": fp.fingerprint_id,
                    "sample_count": fp.sample_count,
                }),
            }) {
                tracing::error!(error = %e, "audit persistence failed");
                return ExitCode::FAILURE;
            }
            println!("{}", serde_json::to_string_pretty(&fp).unwrap_or_default());
            ExitCode::SUCCESS
        }
        Commands::Diff { endpoint_id, limit } => {
            let (store, audit) = match bootstrap_storage(&cfg) {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!(error = %err, "bootstrap failed");
                    return ExitCode::FAILURE;
                }
            };
            let ep = EndpointId(endpoint_id.clone());
            let baseline = match store.latest_fingerprint(&ep) {
                Ok(Some(fp)) => fp,
                Ok(None) => {
                    tracing::error!(%endpoint_id, "no baseline fingerprint found; run `arx fingerprint` first");
                    return ExitCode::FAILURE;
                }
                Err(err) => {
                    tracing::error!(error = %err, "failed to load baseline fingerprint");
                    return ExitCode::FAILURE;
                }
            };
            let obs = match store.list_observations(Some(&ep), limit) {
                Ok(o) => o,
                Err(err) => {
                    tracing::error!(error = %err, "failed to load candidate observations");
                    return ExitCode::FAILURE;
                }
            };
            let now_ms = SystemClock.now_utc_ms();
            let candidate = match FingerprintBuilder::from_observations(&ep, &obs, now_ms) {
                Ok(fp) => fp,
                Err(err) => {
                    tracing::error!(error = %err, "failed to build candidate fingerprint");
                    return ExitCode::FAILURE;
                }
            };
            let edges = store.list_field_usages(&ep).unwrap_or_default();
            let report =
                BehaviouralDriftEngine::analyze_fingerprints(&baseline, &candidate, &edges, now_ms);
            if let Err(e) = audit.append(AuditEntryInput {
                actor: "arx-cli".to_string(),
                action: "DRIFT_REPORT_GENERATED".to_string(),
                resource_id: endpoint_id,
                payload: serde_json::json!({
                    "report_id": report.report_id,
                    "classification": report.verdict.classification,
                    "impact_score": report.verdict.impact_score,
                    "findings": report.explanations.len(),
                }),
            }) {
                tracing::error!(error = %e, "audit persistence failed");
                return ExitCode::FAILURE;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_default()
            );
            ExitCode::SUCCESS
        }
        Commands::Adapter(adp_cmd) => {
            let (store, audit) = match bootstrap_storage(&cfg) {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!(error = %err, "bootstrap failed");
                    return ExitCode::FAILURE;
                }
            };
            let now_ms = SystemClock.now_utc_ms();

            match adp_cmd.action {
                AdapterAction::Propose { endpoint_id, limit } => {
                    let ep = EndpointId(endpoint_id.clone());
                    let Ok(Some(baseline)) = store.latest_fingerprint(&ep) else {
                        tracing::error!(%endpoint_id, "no baseline fingerprint found");
                        return ExitCode::FAILURE;
                    };
                    let Ok(obs) = store.list_observations(Some(&ep), limit) else {
                        tracing::error!(%endpoint_id, "failed to load observations");
                        return ExitCode::FAILURE;
                    };
                    let Ok(candidate) = FingerprintBuilder::from_observations(&ep, &obs, now_ms)
                    else {
                        tracing::error!(%endpoint_id, "failed to build candidate fingerprint");
                        return ExitCode::FAILURE;
                    };
                    let edges = store.list_field_usages(&ep).unwrap_or_default();
                    let report = BehaviouralDriftEngine::analyze_fingerprints(
                        &baseline, &candidate, &edges, now_ms,
                    );
                    let version = store.next_adapter_version(&ep).unwrap_or(1);
                    match AdapterSynthesizer::synthesize(&report, &baseline, version, now_ms) {
                        Ok(proposal) => {
                            if let Err(e) = store.save_adapter_proposal(
                                &proposal,
                                "arx-cli",
                                Some("synthesized from drift report"),
                                now_ms,
                            ) {
                                tracing::error!(error = %e, "failed to save proposal");
                                return ExitCode::FAILURE;
                            }
                            if let Err(e) = audit.append(AuditEntryInput {
                                actor: "arx-cli".to_string(),
                                action: "ADAPTER_PROPOSED".to_string(),
                                resource_id: proposal.spec.adapter_id.0.clone(),
                                payload: serde_json::json!({
                                    "endpoint_id": endpoint_id,
                                    "version": proposal.version,
                                    "safety_class": proposal.safety_class,
                                    "artifact_sha256": proposal.spec.artifact_sha256,
                                }),
                            }) {
                                tracing::error!(error = %e, "audit persistence failed");
                                return ExitCode::FAILURE;
                            }
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&proposal).unwrap_or_default()
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            tracing::error!(error = %e, "adapter synthesis rejected by safety gate");
                            ExitCode::FAILURE
                        }
                    }
                }
                AdapterAction::Inspect { id } => {
                    match store.get_adapter_proposal(&AdapterId(id.clone())) {
                        Ok(Some(p)) => {
                            println!("{}", serde_json::to_string_pretty(&p).unwrap_or_default());
                            ExitCode::SUCCESS
                        }
                        Ok(None) => {
                            tracing::error!(adapter_id = %id, "adapter proposal not found");
                            ExitCode::FAILURE
                        }
                        Err(e) => {
                            tracing::error!(error = %e, "failed to inspect adapter");
                            ExitCode::FAILURE
                        }
                    }
                }
                AdapterAction::Validate { id } => {
                    let adp_id = AdapterId(id);
                    let Ok(Some(proposal)) = store.get_adapter_proposal(&adp_id) else {
                        tracing::error!("adapter proposal not found");
                        return ExitCode::FAILURE;
                    };
                    let _ = store.transition_adapter_state(
                        &adp_id,
                        AdapterLifecycleState::Validating,
                        "arx-cli",
                        Some("starting AST validation"),
                        now_ms,
                    );
                    match validate_adapter_spec(&proposal.spec, SandboxLimits::default()) {
                        Ok(()) => {
                            let updated = match store.transition_adapter_state(
                                &adp_id,
                                AdapterLifecycleState::Validated,
                                "arx-cli",
                                Some("AST validation passed"),
                                now_ms + 1,
                            ) {
                                Ok(u) => u,
                                Err(e) => {
                                    tracing::error!(error = %e, "failed to transition to VALIDATED");
                                    return ExitCode::FAILURE;
                                }
                            };
                            if let Err(e) = audit.append(AuditEntryInput {
                                actor: "arx-cli".to_string(),
                                action: "ADAPTER_VALIDATED".to_string(),
                                resource_id: adp_id.0,
                                payload: serde_json::json!({"passed": true}),
                            }) {
                                tracing::error!(error = %e, "audit persistence failed");
                                return ExitCode::FAILURE;
                            }
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&updated).unwrap_or_default()
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            let _ = store.transition_adapter_state(
                                &adp_id,
                                AdapterLifecycleState::Rejected,
                                "arx-cli",
                                Some(&e.to_string()),
                                now_ms + 1,
                            );
                            tracing::error!(error = %e, "AST validation failed");
                            ExitCode::FAILURE
                        }
                    }
                }
                AdapterAction::Regress { id, schema } => {
                    let adp_id = AdapterId(id);
                    let Ok(Some(proposal)) = store.get_adapter_proposal(&adp_id) else {
                        tracing::error!("adapter proposal not found");
                        return ExitCode::FAILURE;
                    };
                    let contract_schema = if let Some(schema_path) = schema {
                        let Ok(raw) = std::fs::read_to_string(&schema_path) else {
                            tracing::error!(path = %schema_path.display(), "failed to read consumer schema file");
                            return ExitCode::FAILURE;
                        };
                        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
                            tracing::error!(path = %schema_path.display(), "invalid JSON in consumer schema file");
                            return ExitCode::FAILURE;
                        };
                        val
                    } else {
                        let Ok(Some(base_fp)) =
                            store.latest_fingerprint(&proposal.spec.endpoint_id)
                        else {
                            tracing::error!("missing consumer --schema and no baseline fingerprint found in SQLite");
                            return ExitCode::FAILURE;
                        };
                        let Some(shape) = base_fp
                            .shape_by_status
                            .iter()
                            .find(|(&s, _)| (200..300).contains(&s))
                            .map(|(_, m)| m)
                        else {
                            tracing::error!(
                                "baseline fingerprint has no 2xx shape to derive contract schema"
                            );
                            return ExitCode::FAILURE;
                        };
                        let required_fields: Vec<String> = shape
                            .iter()
                            .filter(|(k, p)| {
                                k.matches('/').count() == 1 && p.presence_ratio >= 0.99
                            })
                            .map(|(k, _)| k.trim_start_matches('/').to_string())
                            .collect();
                        if required_fields.is_empty() {
                            tracing::error!("baseline fingerprint yielded 0 required top-level fields; provide --schema");
                            return ExitCode::FAILURE;
                        }
                        serde_json::json!({
                            "type": "object",
                            "required": required_fields,
                        })
                    };

                    let Ok(obs) = store.list_observations(Some(&proposal.spec.endpoint_id), 50)
                    else {
                        tracing::error!("failed to load observations for regression");
                        return ExitCode::FAILURE;
                    };
                    let mut baseline_samples = Vec::new();
                    let mut drifted_samples = Vec::new();
                    for o in obs {
                        if let Some(body) = o.body_json {
                            if arx_drift::validate_json_against_schema(&contract_schema, &body)
                                .is_ok()
                            {
                                baseline_samples.push(body);
                            } else {
                                drifted_samples.push(body);
                            }
                        }
                    }
                    if baseline_samples.is_empty() || drifted_samples.is_empty() {
                        tracing::error!(
                            baseline_count = baseline_samples.len(),
                            drifted_count = drifted_samples.len(),
                            "regression requires both baseline and drifted observation samples"
                        );
                        return ExitCode::FAILURE;
                    }

                    let reg = RegressionEngine::run(
                        &proposal,
                        &contract_schema,
                        &baseline_samples,
                        &drifted_samples,
                        now_ms,
                    );
                    if let Err(e) = store.save_regression_report(&reg) {
                        tracing::error!(error = %e, "failed to persist regression report");
                        return ExitCode::FAILURE;
                    }
                    if let Err(e) = audit.append(AuditEntryInput {
                        actor: "arx-cli".to_string(),
                        action: "ADAPTER_REGRESSION_RUN".to_string(),
                        resource_id: adp_id.0.clone(),
                        payload: serde_json::json!({
                            "passed": reg.passed,
                            "version": reg.version,
                            "artifact_sha256": reg.artifact_sha256,
                            "consumer_schema_ref": reg.consumer_schema_ref,
                        }),
                    }) {
                        tracing::error!(error = %e, "audit persistence failed");
                        return ExitCode::FAILURE;
                    }
                    if reg.passed {
                        if proposal.safety_class != AdapterSafetyClass::Tier0LosslessResponse {
                            if let Err(e) = store.transition_adapter_state(
                                &adp_id,
                                AdapterLifecycleState::AwaitingApproval,
                                "arx-cli",
                                Some("regression passed; awaiting human approval"),
                                now_ms + 1,
                            ) {
                                tracing::error!(error = %e, "failed to transition to AWAITING_APPROVAL");
                                return ExitCode::FAILURE;
                            }
                        }
                        println!("{}", serde_json::to_string_pretty(&reg).unwrap_or_default());
                        ExitCode::SUCCESS
                    } else {
                        let _ = store.transition_adapter_state(
                            &adp_id,
                            AdapterLifecycleState::Rejected,
                            "arx-cli",
                            Some("regression suite failed"),
                            now_ms + 1,
                        );
                        println!("{}", serde_json::to_string_pretty(&reg).unwrap_or_default());
                        ExitCode::FAILURE
                    }
                }
                AdapterAction::Approve { id, actor, note } => {
                    let adp_id = AdapterId(id);
                    match store.transition_adapter_state(
                        &adp_id,
                        AdapterLifecycleState::Approved,
                        &actor,
                        note.as_deref(),
                        now_ms,
                    ) {
                        Ok(updated) => {
                            if let Err(e) = audit.append(AuditEntryInput {
                                actor,
                                action: "ADAPTER_APPROVED".to_string(),
                                resource_id: adp_id.0,
                                payload: serde_json::json!({"note": note}),
                            }) {
                                tracing::error!(error = %e, "audit persistence failed");
                                return ExitCode::FAILURE;
                            }
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&updated).unwrap_or_default()
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            tracing::error!(error = %e, "approval failed");
                            ExitCode::FAILURE
                        }
                    }
                }
                AdapterAction::Reject { id, actor, note } => {
                    let adp_id = AdapterId(id);
                    match store.transition_adapter_state(
                        &adp_id,
                        AdapterLifecycleState::Rejected,
                        &actor,
                        note.as_deref(),
                        now_ms,
                    ) {
                        Ok(updated) => {
                            if let Err(e) = audit.append(AuditEntryInput {
                                actor,
                                action: "ADAPTER_REJECTED".to_string(),
                                resource_id: adp_id.0,
                                payload: serde_json::json!({"note": note}),
                            }) {
                                tracing::error!(error = %e, "audit persistence failed");
                                return ExitCode::FAILURE;
                            }
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&updated).unwrap_or_default()
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            tracing::error!(error = %e, "rejection failed");
                            ExitCode::FAILURE
                        }
                    }
                }
                AdapterAction::Activate { id, actor } => {
                    let adp_id = AdapterId(id);
                    match store.transition_adapter_state(
                        &adp_id,
                        AdapterLifecycleState::Active,
                        &actor,
                        Some("activated"),
                        now_ms,
                    ) {
                        Ok(updated) => {
                            if let Err(e) = audit.append(AuditEntryInput {
                                actor,
                                action: "ADAPTER_ACTIVATED".to_string(),
                                resource_id: adp_id.0,
                                payload: serde_json::json!({
                                    "endpoint_id": updated.spec.endpoint_id.0,
                                    "artifact_sha256": updated.spec.artifact_sha256,
                                }),
                            }) {
                                tracing::error!(error = %e, "audit persistence failed");
                                return ExitCode::FAILURE;
                            }
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&updated).unwrap_or_default()
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            tracing::error!(error = %e, "activation failed");
                            ExitCode::FAILURE
                        }
                    }
                }
                AdapterAction::Rollback {
                    endpoint_id,
                    actor,
                    reason,
                } => {
                    let ep = EndpointId(endpoint_id.clone());
                    match store.rollback_active_adapter(&ep, &actor, &reason, now_ms) {
                        Ok((rolled_back, restored)) => {
                            if let Err(e) = audit.append(AuditEntryInput {
                                actor,
                                action: "ADAPTER_ROLLED_BACK".to_string(),
                                resource_id: endpoint_id,
                                payload: serde_json::json!({
                                    "rolled_back": rolled_back.0,
                                    "restored": restored.as_ref().map(|a| &a.0),
                                    "reason": reason,
                                }),
                            }) {
                                tracing::error!(error = %e, "audit persistence failed");
                                return ExitCode::FAILURE;
                            }
                            println!(
                                "{}",
                                serde_json::json!({
                                    "rolled_back": rolled_back.0,
                                    "restored": restored.map(|a| a.0),
                                })
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            tracing::error!(error = %e, "rollback failed");
                            ExitCode::FAILURE
                        }
                    }
                }
                AdapterAction::History { endpoint_id } => {
                    match store.list_adapter_history(&EndpointId(endpoint_id)) {
                        Ok(hist) => {
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&hist).unwrap_or_default()
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            tracing::error!(error = %e, "failed to load adapter history");
                            ExitCode::FAILURE
                        }
                    }
                }
                AdapterAction::Apply { endpoint_id, json } => {
                    let active = match store.verify_active_adapter_ready(&EndpointId(endpoint_id)) {
                        Ok(a) => a,
                        Err(e) => {
                            tracing::error!(error = %e, "active adapter verification failed");
                            return ExitCode::FAILURE;
                        }
                    };
                    let Ok(input_val) = serde_json::from_str::<serde_json::Value>(&json) else {
                        tracing::error!("invalid JSON input");
                        return ExitCode::FAILURE;
                    };
                    let interp = RestrictedTransformInterpreter;
                    match interp.apply(&active.spec, &input_val, SandboxLimits::default()) {
                        Ok(out) => {
                            println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            tracing::error!(error = %e, "adapter apply failed");
                            ExitCode::FAILURE
                        }
                    }
                }
            }
        }
        Commands::Dependency(dep_cmd) => {
            let (store, audit) = match bootstrap_storage(&cfg) {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!(error = %err, "bootstrap failed");
                    return ExitCode::FAILURE;
                }
            };
            let now_ms = SystemClock.now_utc_ms();

            match dep_cmd.action {
                DependencyAction::Register(reg_cmd) => {
                    match reg_cmd.target {
                        DependencyRegisterTarget::Node {
                            id,
                            kind,
                            name,
                            criticality,
                            endpoint_id,
                        } => {
                            let Ok(parsed_kind) = serde_json::from_str::<DependencyEntityKind>(
                                &format!("\"{}\"", kind.to_ascii_uppercase()),
                            ) else {
                                tracing::error!(%kind, "invalid dependency entity kind");
                                return ExitCode::FAILURE;
                            };
                            let Ok(parsed_crit) = serde_json::from_str::<CriticalityTier>(
                                &format!("\"{}\"", criticality.to_ascii_uppercase()),
                            ) else {
                                tracing::error!(%criticality, "invalid criticality tier (P0..P3)");
                                return ExitCode::FAILURE;
                            };
                            let node = DependencyNode {
                                node_id: id.clone(),
                                kind: parsed_kind,
                                name,
                                criticality: parsed_crit,
                                endpoint_id: endpoint_id.map(EndpointId),
                                metadata: BTreeMap::new(),
                                created_at_ms: now_ms,
                            };
                            let audit_input = AuditEntryInput {
                                actor: "arx-cli".to_string(),
                                action: "DEPENDENCY_NODE_REGISTERED".to_string(),
                                resource_id: id,
                                payload: serde_json::json!({"kind": parsed_kind, "criticality": parsed_crit}),
                            };
                            if let Err(e) =
                                store.upsert_dependency_node_audited(&node, &audit_input, now_ms)
                            {
                                tracing::error!(error = %e, "failed to register dependency node");
                                return ExitCode::FAILURE;
                            }
                            if let Err(e) = store.flush_audit_outbox(audit.as_ref(), now_ms) {
                                tracing::error!(error = %e, "audit outbox delivery failed (queued for retry)");
                                return ExitCode::FAILURE;
                            }
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&node).unwrap_or_default()
                            );
                            ExitCode::SUCCESS
                        }
                        DependencyRegisterTarget::Edge {
                            id,
                            from,
                            to,
                            relation,
                            pointer,
                            evidence,
                            evidence_ref,
                            confidence,
                            note,
                        } => {
                            let Ok(parsed_rel) = serde_json::from_str::<DependencyRelation>(
                                &format!("\"{}\"", relation.to_ascii_uppercase()),
                            ) else {
                                tracing::error!(%relation, "invalid dependency relation");
                                return ExitCode::FAILURE;
                            };
                            let Ok(parsed_ev) = serde_json::from_str::<DependencyEvidenceKind>(
                                &format!("\"{}\"", evidence.to_ascii_uppercase()),
                            ) else {
                                tracing::error!(%evidence, "invalid dependency evidence kind");
                                return ExitCode::FAILURE;
                            };
                            let edge = DependencyEdge {
                                edge_id: id.clone(),
                                from_node_id: from,
                                to_node_id: to,
                                relation: parsed_rel,
                                field_pointer: pointer,
                                access_mode: Some(AccessMode::ReadRequired),
                                evidence_kind: parsed_ev,
                                evidence_ref,
                                confidence,
                                first_observed_ms: now_ms,
                                last_observed_ms: now_ms,
                                note,
                            };
                            let audit_input = AuditEntryInput {
                                actor: "arx-cli".to_string(),
                                action: "DEPENDENCY_EDGE_REGISTERED".to_string(),
                                resource_id: id,
                                payload: serde_json::json!({"relation": parsed_rel, "confidence": confidence}),
                            };
                            if let Err(e) =
                                store.upsert_dependency_edge_audited(&edge, &audit_input, now_ms)
                            {
                                tracing::error!(error = %e, "failed to register dependency edge");
                                return ExitCode::FAILURE;
                            }
                            if let Err(e) = store.flush_audit_outbox(audit.as_ref(), now_ms) {
                                tracing::error!(error = %e, "audit outbox delivery failed (queued for retry)");
                                return ExitCode::FAILURE;
                            }
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&edge).unwrap_or_default()
                            );
                            ExitCode::SUCCESS
                        }
                    }
                }
                DependencyAction::List { endpoint_id } => match store.list_dependency_nodes() {
                    Ok(nodes) => {
                        let filtered: Vec<_> = match endpoint_id {
                            Some(ref ep) => nodes
                                .into_iter()
                                .filter(|n| {
                                    n.endpoint_id.as_ref().map(|e| e.0.as_str())
                                        == Some(ep.as_str())
                                })
                                .collect(),
                            None => nodes,
                        };
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&filtered).unwrap_or_default()
                        );
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "failed to list dependency nodes");
                        ExitCode::FAILURE
                    }
                },
                DependencyAction::Inspect { id } => {
                    let Ok(Some(node)) = store.get_dependency_node(&id) else {
                        tracing::error!(node_id = %id, "dependency node not found");
                        return ExitCode::FAILURE;
                    };
                    let edges = store.list_dependency_edges().unwrap_or_default();
                    let incoming: Vec<_> = edges.iter().filter(|e| e.to_node_id == id).collect();
                    let outgoing: Vec<_> = edges.iter().filter(|e| e.from_node_id == id).collect();
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "node": node,
                            "incoming_edges": incoming,
                            "outgoing_edges": outgoing,
                        }))
                        .unwrap_or_default()
                    );
                    ExitCode::SUCCESS
                }
                DependencyAction::Graph => {
                    let Ok(nodes) = store.list_dependency_nodes() else {
                        tracing::error!("failed to load dependency nodes");
                        return ExitCode::FAILURE;
                    };
                    let Ok(edges) = store.list_dependency_edges() else {
                        tracing::error!("failed to load dependency edges");
                        return ExitCode::FAILURE;
                    };
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "nodes": nodes,
                            "edges": edges,
                        }))
                        .unwrap_or_default()
                    );
                    ExitCode::SUCCESS
                }
            }
        }
        Commands::Impact(imp_cmd) => {
            let (store, audit) = match bootstrap_storage(&cfg) {
                Ok(res) => res,
                Err(err) => {
                    tracing::error!(error = %err, "bootstrap failed");
                    return ExitCode::FAILURE;
                }
            };
            let now_ms = SystemClock.now_utc_ms();

            match imp_cmd.action {
                ImpactAction::Analyze { endpoint_id, limit } => {
                    let ep = EndpointId(endpoint_id.clone());
                    let Ok(Some(baseline)) = store.latest_fingerprint(&ep) else {
                        tracing::error!(%endpoint_id, "no baseline fingerprint found");
                        return ExitCode::FAILURE;
                    };
                    let Ok(obs) = store.list_observations(Some(&ep), limit) else {
                        tracing::error!(%endpoint_id, "failed to load observations");
                        return ExitCode::FAILURE;
                    };
                    let Ok(candidate) = FingerprintBuilder::from_observations(&ep, &obs, now_ms)
                    else {
                        tracing::error!(%endpoint_id, "failed to build candidate fingerprint");
                        return ExitCode::FAILURE;
                    };
                    let report = BehaviouralDriftEngine::analyze_fingerprints(
                        &baseline,
                        &candidate,
                        &[],
                        now_ms,
                    );
                    let Ok(nodes) = store.list_dependency_nodes() else {
                        tracing::error!("failed to load dependency nodes");
                        return ExitCode::FAILURE;
                    };
                    let Ok(edges) = store.list_dependency_edges() else {
                        tracing::error!("failed to load dependency edges");
                        return ExitCode::FAILURE;
                    };
                    let verified_active = store.verify_active_adapter_ready(&ep).ok();
                    let run = ImpactAnalysisEngine::analyze(
                        &report,
                        &nodes,
                        &edges,
                        verified_active.as_ref(),
                        now_ms,
                    );
                    let snapshot = match ImpactAnalysisEngine::build_snapshot(
                        &run.run_id,
                        &report,
                        &nodes,
                        &edges,
                        verified_active.as_ref(),
                    ) {
                        Ok(s) => s,
                        Err(e) => {
                            tracing::error!(error = %e, "failed to build impact snapshot");
                            return ExitCode::FAILURE;
                        }
                    };
                    let audit_input = AuditEntryInput {
                        actor: "arx-cli".to_string(),
                        action: "IMPACT_ANALYSIS_RUN".to_string(),
                        resource_id: run.run_id.clone(),
                        payload: serde_json::json!({
                            "endpoint_id": endpoint_id,
                            "overall_impact_score": run.overall_impact_score,
                            "overall_tier": run.overall_tier,
                            "blast_radius_count": run.blast_radius_count,
                            "snapshot_sha256": snapshot.snapshot_sha256,
                        }),
                    };
                    if let Err(e) = store.save_impact_run_with_snapshot_audited(
                        &run,
                        &snapshot,
                        &audit_input,
                        now_ms,
                    ) {
                        tracing::error!(error = %e, "failed to save impact run");
                        return ExitCode::FAILURE;
                    }
                    if let Err(e) = store.flush_audit_outbox(audit.as_ref(), now_ms) {
                        tracing::error!(error = %e, "audit outbox delivery failed (queued for retry)");
                        return ExitCode::FAILURE;
                    }
                    println!("{}", serde_json::to_string_pretty(&run).unwrap_or_default());
                    ExitCode::SUCCESS
                }
                ImpactAction::Inspect { id } => match store.get_impact_run(&id) {
                    Ok(Some(run)) => {
                        println!("{}", serde_json::to_string_pretty(&run).unwrap_or_default());
                        ExitCode::SUCCESS
                    }
                    Ok(None) => {
                        tracing::error!(run_id = %id, "impact run not found");
                        ExitCode::FAILURE
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "failed to inspect impact run");
                        ExitCode::FAILURE
                    }
                },
                ImpactAction::History { endpoint_id, limit } => {
                    let ep = endpoint_id.map(EndpointId);
                    match store.list_impact_runs(ep.as_ref(), limit) {
                        Ok(runs) => {
                            println!(
                                "{}",
                                serde_json::to_string_pretty(&runs).unwrap_or_default()
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            tracing::error!(error = %e, "failed to list impact runs");
                            ExitCode::FAILURE
                        }
                    }
                }
                ImpactAction::Reproduce { id } => match store.get_impact_run_snapshot(&id) {
                    Ok(Some(snap)) => {
                        match ImpactAnalysisEngine::reproduce_from_snapshot(&snap, now_ms) {
                            Ok(repro) => {
                                println!(
                                    "{}",
                                    serde_json::to_string_pretty(&repro).unwrap_or_default()
                                );
                                ExitCode::SUCCESS
                            }
                            Err(e) => {
                                tracing::error!(error = %e, "failed to reproduce impact run");
                                ExitCode::FAILURE
                            }
                        }
                    }
                    Ok(None) => {
                        tracing::error!(run_id = %id, "impact snapshot not found");
                        ExitCode::FAILURE
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "failed to load impact snapshot");
                        ExitCode::FAILURE
                    }
                },
            }
        }
    }
}
