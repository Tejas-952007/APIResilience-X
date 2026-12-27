# Project Understanding — APIResilience-X (`arx`)

**Repository:** `https://github.com/Tejas-952007/APIResilience-X`  
**Local Workspace:** `/home/tejas/APIResilience-X`  
**Tagline:** *An Adaptive Runtime for Detecting, Understanding, and Recovering from Undocumented API Changes*  
**Hackathon Track:** HackWave 3.0 — Problem Statement 3: *The Internet After the API*  
**Maturity:** Complete Working Prototype + Final Demo (`Phase 0` through `Phase 7D-4` implemented, verified, and live-recorded).

---

## 1. What Problem Does APIResilience-X Solve?
Modern applications depend on external HTTP/JSON APIs (customer profiles, payment gateways, inventory services). When an upstream provider deploys an **undocumented breaking change** (such as renaming `name` → `display_name`, removing a required field like `email`, changing `amount_cents` from integer to string/dollars, or returning `HTTP 429` / `503`), downstream consumers fail silently or crash in production.

**APIResilience-X** closes this gap with a deterministic, fail-closed, 6-stage runtime:
1. **Observe** real upstream HTTP/JSON responses safely (`arx-probe`).
2. **Learn** statistical behavioural baselines (`BehaviourFingerprint`) with noise filtering (`arx-drift`).
3. **Detect & Classify** structural, semantic, and operational drift with explainable reports (`arx-drift`).
4. **Map Blast Radius** across an explainable persistent dependency graph (`arx-drift` + `arx-store`).
5. **Synthesize, Validate & Regress** pure-data `TransformOp` compatibility adapters — while hard-rejecting unsafe repairs (`arx-adapter`).
6. **Approve, Activate & Audit** with mandatory human confirmation for non-trivial changes, `< 100 ms` atomic rollback, and a SHA-256 hash-chained audit log (`arx-store`, `arx-cli`, `web/`).

---

## 2. Verified Implementation Footprint
- **Backend Language:** Native Rust (`edition = "2021"`, `unsafe_code = "forbid"`, `clippy::all = "warn"`).
- **Six-Crate Acyclic Workspace:** `arx-core`, `arx-probe`, `arx-drift`, `arx-adapter`, `arx-store`, `arx-cli`.
- **Persistence:** SQLite (`rusqlite` bundled, WAL mode) with idempotent `BEGIN IMMEDIATE` migrations `V1`–`V8` (`18` tables) + transactional `audit_outbox` + cross-process `AuditFileLock` flushing to `audit/arx-audit.jsonl`.
- **Control Plane & Surfaces:**
  - **Axum HTTP Control Plane** (`arx serve`): 20+ `/api/*` endpoints + `/healthz` + `/readyz` + embedded static React UI.
  - **React 18 + TypeScript + Vite Console** (`web/`): 9 views (`Overview`, `Dependency Topology`, `API Observability`, `Drift Intelligence`, `Impact Analysis`, `Adapter & Recovery`, `Simulator Management`, `Audit & Evidence`, `Docs & Reference`), interactive SVG Topology Graph, 7-mission Guided Academy, 6-stage Recovery Wizard, and Overview KPI/429/Risk charts.
  - **CLI & Ratatui TUI** (`arx` & `arx tui`): 13 CLI subcommands + 8-tab interactive terminal workspace.
  - **Built-In Simulators** (`arx sim start`): Customer (`:9101`), Payment (`:9102`), Inventory (`:9103`) supporting 8 controlled drift & outage scenarios.
  - **VitePress Technical Docs Site** (`documentation/`) + GitHub Pages workflow (`.github/`).

---

## 3. Verified Execution & Demo Evidence
- `cargo fmt --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`: **PASS** (exit `0`).
- `cd web && npm run test:academy && npm run build`: **12/12** unit tests pass, **53** Vite modules built cleanly.
- `./scripts/demo_e2e.sh`: **9/9** E2E stages pass (`SOFT_BREAKING` `59/100` → blast radius `2 -> 0` → `FULLY_PROTECTED` → `required_field_removed` rejected → `47` audit entries).
- Live Chrome E2E demo video recorded in [`demo/apiresilience-x-demo.mp4`](file:///home/tejas/APIResilience-X/demo/apiresilience-x-demo.mp4).
