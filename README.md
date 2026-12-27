# APIResilience-X (`arx`)

Autonomous API drift detection, semantic compatibility assessment, dependency impact scoring, and safe adapter recovery — built in native Rust.

## Status

- **Phase 0 (Architecture, Algorithm, Security, QA & Skill Audit):** Complete — see [docs/PROJECT_SPECIFICATION.md](docs/PROJECT_SPECIFICATION.md).
- **Phase 1 (Rust Workspace Foundation):** Implemented — 6-crate Cargo workspace (`arx-core`, `arx-probe`, `arx-drift`, `arx-adapter`, `arx-store`, `arx-cli`), SQLite WAL migrations, hash-chained JSONL audit log, Axum `/healthz` & `/readyz` server, and unit/integration tests.

## Workspace Crates

| Crate | Responsibility |
| :--- | :--- |
| `arx-core` | Shared domain types, error taxonomy, config validation, secret redaction, and port traits |
| `arx-probe` | Bounded HTTP/TLS transport (`reqwest` + `rustls`), SSRF URL/IP validation, and timeout/size guards |
| `arx-drift` | Draft 2020-12 JSON Schema validation and drift/impact analysis boundaries |
| `arx-adapter` | Pure-data `TransformOp` AST validation and sandbox boundary (execution disabled in Phase 1) |
| `arx-store` | `rusqlite` SQLite WAL persistence, idempotent migrations, and SHA-256 hash-chained JSONL audit log |
| `arx-cli` | `arx` CLI (`migrate`, `health`, `serve`), structured `tracing` logs, and Axum health server |

## Quick Start

```bash
# Run formatting, compilation, tests, and strict clippy lints
cargo fmt --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets --all-features -- -D warnings

# Run migrations and start the health server
cargo run -p arx-cli -- migrate
cargo run -p arx-cli -- serve --listen 127.0.0.1:8080
```

## Documentation

- **Full Technical Documentation Website (VitePress / GitHub Pages):** `documentation/` → `https://tejas-ingle.github.io/APIResilience-X/` *(enable via **Settings → Pages → Source: GitHub Actions**; workflow in `.github/workflows/deploy-docs.yml`)*
- [Master Documentation Audit](docs/MASTER_DOCUMENTATION_AUDIT.md)
- [Project Specification (Phase 0)](docs/PROJECT_SPECIFICATION.md)
- [Crate Boundaries](docs/CRATE_BOUNDARIES.md)
- [Data Model](docs/DATA_MODEL.md)
- [Development Setup](docs/DEVELOPMENT_SETUP.md)
- [Final Demo Runbook](docs/FINAL_DEMO_RUNBOOK.md)
