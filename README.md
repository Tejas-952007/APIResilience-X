# APIResilience-X (`arx`)

> **An Adaptive Runtime for Detecting, Understanding, and Recovering from Undocumented API Changes**  
> Built for **HackWave 3.0 — Problem Statement 3 (*The Internet After the API*)**

- **Live Deployed App (Render):** https://apiresilience-x.onrender.com
- **104s End-to-End Demo Video:** [demo/apiresilience-x-demo.mp4](demo/apiresilience-x-demo.mp4)
- **Hackathon Presentation:** [APIResilience-X_Final.pptx](APIResilience-X_Final.pptx)

---

## What It Does

1. **SSRF-Safe Live Probing (`arx-probe`):** Executes real HTTP/JSON observations while blocking private IPv4/IPv6/NAT64/link-local targets, DNS rebinding, redirect loops, >10 MB payloads, and JSON nesting > 64 levels, while scrubbing secrets.
2. **Behavioural Fingerprinting & Drift Detection (`arx-drift`):** Learns statistical baselines (`ShapeTrie` `[*]` folding, nearest-rank quantiles, MAD, Shannon-entropy ephemeral-ID tagging) and detects structural, semantic, and operational (`429` / `503`) drift.
3. **Dependency Impact & Blast Radius (`arx-drift` + `arx-store`):** Maps affected downstream workflows across a persistent dependency graph using segment-aware RFC 6901 matching and immutable `ImpactRunSnapshot` records.
4. **Safe Pure-Data Recovery (`arx-adapter`):** Synthesizes deterministic `TransformOp` AST adapters (`RenameField`, `CopyField`, `SetDefault`) sealed with canonical `artifact_sha256`, enforces 7 unsafe-repair rejection gates, validates against Consumer JSON Schema, and requires explicit human approval.
5. **Tamper-Evident Audit Outbox (`arx-store`):** Persists state in SQLite WAL (`V1–V8`, `18` tables) with an atomic `audit_outbox` and cross-process `AuditFileLock` flushing idempotently to `audit/arx-audit.jsonl`.

---

## Six-Crate Acyclic Workspace (`unsafe_code = "forbid"`)

| Crate | Responsibility |
| :--- | :--- |
| `arx-core` | Shared domain DTOs, error taxonomy, JSON depth guard (`64`), secret redaction, and port traits |
| `arx-probe` | `BoundedHttpClient` & `ApiObserver` (SSRF guard, `rustls`, bounded streaming, redaction) |
| `arx-drift` | `FingerprintBuilder`, `BehaviouralDriftEngine`, `ImpactAnalysisEngine`, JSON Schema validation |
| `arx-adapter` | `AdapterSynthesizer`, `RestrictedTransformInterpreter`, SHA-256 verification, `RegressionEngine` |
| `arx-store` | `SqliteStore` (WAL, `BEGIN IMMEDIATE` migrations `V1–V8`), `JsonlAuditSink`, `AuditOutbox` |
| `arx-cli` | 13-command `arx` CLI, Axum Control Plane (`:8080`), 3 HTTP Simulators (`:9101–:9103`), Ratatui TUI |

---

## Quick Start

```bash
# 1. Start the 3 local simulated external APIs (Customer :9101, Payment :9102, Inventory :9103)
cargo run -p arx-cli -- sim start

# 2. Start the Control Plane + Web UI (http://127.0.0.1:8080)
cargo run -p arx-cli -- serve --listen 127.0.0.1:8080 --allow-local-http

# 3. Launch the interactive Ratatui Terminal UI
cargo run -p arx-cli -- tui --allow-local-http

# 4. Run the automated 9-stage E2E demo
./scripts/demo_e2e.sh
```

## Verification

```bash
cargo fmt --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets --all-features -- -D warnings
cd web && npm run test:academy && npm run build
```

## Documentation

- **In-App Interactive Docs & Troubleshooting Hub:** Open the **Docs & Guide** tab inside the Web Console (`9` chapters including *8. Troubleshooting & Error Solver*).
- [Project Specification](docs/PROJECT_SPECIFICATION.md)
- [Master Documentation Audit](docs/MASTER_DOCUMENTATION_AUDIT.md)
- [Final Product Verification Report](docs/FINAL_PRODUCT_VERIFICATION_REPORT.md)
- [Crate Boundaries](docs/CRATE_BOUNDARIES.md)
- [Demo Runbook](docs/DEMO_RUNBOOK.md)
- [VitePress Source (`documentation/`)](documentation/)
