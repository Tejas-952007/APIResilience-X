# Crate Boundaries — APIResilience-X

APIResilience-X is structured as a **6-crate Cargo workspace** (`resolver = "2"`) enforcing strict acyclic compile-time boundaries and `unsafe_code = "forbid"`.

## Dependency DAG

```text
arx-cli
 ├── arx-probe   ──▶ arx-core
 ├── arx-drift   ──▶ arx-core
 ├── arx-adapter ──▶ arx-core
 └── arx-store   ──▶ arx-core
```

- **Zero-Cycle Invariant:** `arx-probe`, `arx-drift`, `arx-adapter`, and `arx-store` MUST NEVER depend on one another. All cross-module communication flows through `arx-core` DTOs and port traits, wired exclusively in `arx-cli`.

## Crate Responsibilities & Public Interfaces

| Crate | Public Surface | External Dependencies | Phase 1 Scope |
| :--- | :--- | :--- | :--- |
| `arx-core` | `ArxConfig`, `ArxError`, `RedactedString`, `ApiEndpoint`, `BehaviourFingerprint`, `SchemaSnapshot`, `DriftEvent`, `CompatibilityVerdict`, `DependencyGraphNode`/`Edge`, `TransformOp`, `AdapterSpec`, `AuditEntry`, `HttpTransport`, `Clock`, `StateStore`, `AuditSink`, `AdapterSandbox` | `serde`, `serde_json`, `thiserror`, `sha2`, `hex`, `async-trait`, `url` | Complete domain foundation & unit tests |
| `arx-probe` | `validate_outbound_url`, `is_blocked_ip`, `BoundedHttpClient` (`impl HttpTransport`) | `arx-core`, `reqwest` (`rustls-tls`), `tokio`, `url`, `tracing` | SSRF guard, bounded HTTP/TLS transport |
| `arx-drift` | `DriftAnalyzer` trait, `validate_json_against_schema`, `classify_impact` | `arx-core`, `jsonschema`, `serde`, `serde_json` | JSON Schema validation & Phase 2 trait boundary |
| `arx-adapter` | `validate_adapter_spec`, `DisabledPhase1Sandbox` (`impl AdapterSandbox`) | `arx-core`, `serde`, `serde_json` | Pure-data `TransformOp` AST validator; execution disabled |
| `arx-store` | `SqliteStore` (`open`, `migrate`, `health_check`, `upsert_endpoint`, `impl StateStore`), `JsonlAuditSink` (`impl AuditSink`, `verify_chain`) | `arx-core`, `rusqlite` (`bundled`), `sha2`, `hex`, `tracing` | SQLite WAL, V1 migration, hash-chained JSONL audit |
| `arx-cli` | `init_tracing`, `bootstrap_storage`, `build_router`, `serve_until`, `arx` binary (`migrate`, `health`, `serve`) | All 5 library crates, `axum`, `clap`, `tokio`, `tracing-subscriber` | Startup, `/healthz`, `/readyz`, graceful shutdown |
