# Control Plane, Frontend, Simulator & TUI Architecture

## 1. Axum Control Plane (`crates/arx-cli/src/api.rs`)

The HTTP server (`arx serve`) exposes:
- **Health Endpoints:** `GET /healthz` and `GET /readyz` (verifies SQLite connectivity and schema migration state; returns `503` if unmigrated).
- **Control Plane API (`/api/*`):** 20 JSON routes bridging the React console to `SqliteStore`, `JsonlAuditSink`, `ApiObserver`, `BehaviouralDriftEngine`, `ImpactAnalysisEngine`, `AdapterSynthesizer`, `RegressionEngine`, `RestrictedTransformInterpreter`, and the local simulator control endpoints.
- **Static Asset Serving:** Serves `web/dist/index.html` at `/` and `web/dist/assets/*` at `/assets/:file` with path-traversal protection (`..` and `/` rejected).

---

## 2. React Operator Console (`web/src/`)

Built with React 18, TypeScript 5.6, and Vite 5.4 in a **Graphite + Burnt Orange** left-rail workspace:
- **Shell:** `TopBar.tsx` (sticky `52px` context bar with `BrandLogo`, Endpoint Selector, Audit Chain pill, `Guided Academy`, `Refresh`) + `NavRail.tsx` (`220px` collapsible left rail).
- **9 Views (`web/src/views/`):** `OverviewView`, `TopologyView` (with `TopologyGraph.tsx` pure-SVG layered layout + inspector), `ObservabilityView`, `DriftView`, `ImpactView`, `AdaptersView` (with 6-stage `RecoveryWizard.tsx`), `SimulatorView`, `AuditView`, and `DocsView`.
- **Guided Academy (`web/src/academy/engine.ts`, `GuidedAcademy.tsx`):** 7-mission action-aware onboarding engine persisted in versioned `localStorage` (`arx.academy.v2`).

---

## 3. Simulated External Services (`crates/arx-cli/src/simulator.rs`)

Three independent Axum HTTP servers run on loopback ports (`9101`, `9102`, `9103` by default):
- **Customer API (`:9101`):** `GET /users`, `GET /users/:id`
- **Payment API (`:9102`):** `GET /payments/:id`, `POST /payments`
- **Inventory API (`:9103`):** `GET /products`, `GET /products/:id`

Each service exposes `GET /healthz` and `POST /_sim/scenario` to switch deterministically between `baseline` and its supported fault/drift scenarios.

---

## 4. Ratatui Terminal UI (`crates/arx-cli/src/tui.rs`)

`arx tui` provides an 8-tab terminal control plane (`1:Overview`, `2:Endpoints`, `3:Drift`, `4:Topology`, `5:Impact`, `6:Adapters`, `7:Audit`, `8:Help`) using `ratatui 0.29` and `crossterm 0.28`, reading directly from `SqliteStore`, `JsonlAuditSink`, and simulator `/healthz` probes. Human approval (`approve`) and activation (`activate`) remain restricted to explicit CLI or Web UI confirmation.
