# N. Testing, Verification & Known Limitations

## 1. Automated Test Suites

| Suite | Command | What It Proves |
| --- | --- | --- |
| Core & Probe Security | `cargo test -p arx-core -p arx-probe` | Depth-64 boundary, secret/error redaction, IPv4/IPv6 SSRF blocking, streaming body-limit truncation, timeouts |
| Drift Algorithm Audit | `cargo test -p arx-drift` | Deterministic fingerprinting, 40-case holdout generalization, structural/semantic/operational adversarial cases |
| Adapter & Store | `cargo test -p arx-adapter -p arx-store` | AST validation, SHA-256 tamper rejection, `i64` precision guards, idempotent migrations, hash chain |
| CLI & API Integration | `cargo test -p arx-cli` | Health/readiness, all 8 simulator scenarios, Phase 4–7C security/concurrency/API/recovery regressions, Ratatui `TestBackend` |
| Frontend Academy & Wizard | `cd web && npm run test:academy` | 7-mission ordering, `Next` action enforcement, corrupt `localStorage` recovery, 6-stage Recovery Wizard gating |
| End-to-End Demo | `./scripts/demo_e2e.sh` | Real 9-step CLI lifecycle against 3 live HTTP simulators (`47` audit entries, `SOFT_BREAKING` recovery + `required_field_removed` rejection) |

## 2. What Automated Suites Do Not Prove
- Interactive Chrome DOM rendering, SVG mouse-drag pan, and mobile viewport layout when `chrome_devtools` MCP is disconnected must be verified manually in a browser.
- Interactive PTY keystrokes in `arx tui` should be verified in a real terminal (automated tests verify rendering and small-terminal resize via `TestBackend`).

## 3. Known Limitations & Planned Roadmap
- **Implemented:** 6-crate Rust runtime, SQLite V1–V8 + outbox, 3 HTTP simulators, 20 `/api/*` routes, React 9-view console + SVG topology + Guided Academy + 6-stage Recovery Wizard, `arx tui`, VitePress docs.
- **Planned (Not Yet Implemented):** Multi-user OAuth/RBAC gateway, wildcard `[*]` `TransformOp` array iteration, distributed multi-node storage backend beyond SQLite WAL.
