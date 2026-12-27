# APIResilience-X — Phase 7 Browser-First Product Audit (Read-Only)

**Audit Mode:** Strictly read-only inspection of `crates/arx-cli/src/{api.rs, main.rs, simulator.rs}` and `web/src/{App.tsx, styles.css}`. Zero source, config, database, or migration files were modified.

---

## 1. Backend-to-Frontend Feature Mapping

| Capability | Backend Route (`crates/arx-cli/src/api.rs`) | Frontend Control (`web/src/App.tsx`) | Status |
| --- | --- | --- | --- |
| System Health & KPIs | `GET /healthz`, `GET /readyz`, `GET /api/overview` | Top KPI strip (`Endpoints`, `Graph Nodes/Edges`, `Active Adapters`, `Impact Runs`, `Audit Chain`) | **Mapped** |
| Simulator Lifecycle & Scenarios | **None** (`arx sim start` & `/_sim/scenario` are separate) | **None** | **CLI / `curl` Only** |
| Endpoint Registration | `GET /api/endpoints` only (**no `POST /api/endpoints`**) | Table only (`Registered Endpoints`); no create form | **CLI Only** |
| Dependency Graph Registration | `GET /api/dependencies` only (**no `POST` node/edge**) | `deps.edges` table only (`deps.nodes` fetched but unrendered) | **CLI Only** |
| Live HTTP Observation | `POST /api/observe`, `GET /api/observations` | `Observe Now` button + Observations table | **Mapped** |
| Behaviour Fingerprinting | `POST /api/fingerprint` (**no `GET /api/fingerprints`**) | `Save Baseline Fingerprint` button (`limit: 3` hardcoded) | **Partial** |
| Drift Detection | `GET /api/diff` | `Detect Drift` / `Run Drift Diff` (`limit: 1` hardcoded) | **Mapped** |
| Dependency Impact & History | `POST /api/impact/analyze`, `GET /api/impact/history`, `POST /api/impact/reproduce` | `Analyze Dependency Impact`, History table, `Reproduce` button + banner | **Mapped** |
| Adapter Lifecycle | `GET /api/adapters`, `POST /api/adapters/{propose,:id/validate,:id/regress,:id/approve,:id/reject,:id/activate,rollback,apply}` | Full proposal table + confirmation panel + live recovery comparison | **Mapped** |
| Adapter History | **None** (`list_adapter_history` only in CLI `arx adapter history`) | **None** | **CLI Only** |
| Audit Log & Outbox | `GET /api/audit` (**no `POST /api/audit/flush`**) | Tab 4 tables (`entries` + `outbox`) | **Partial** |

---

## 2. Which Workflows Can Be Completed Entirely in the Browser?

- **Clean-start onboarding (registering simulator/external endpoints + dependency graph + switching simulator scenarios):** **Cannot** be completed in the browser today. On an empty database, `endpoints` is empty, `selectedEp` is `""`, and every primary action button is disabled (`disabled={busy || !selectedEp}`).
- **Post-onboarding operational loop (Observe -> Fingerprint -> Detect Drift -> Analyze Impact -> Propose -> Validate -> Regress -> Approve -> Activate -> Verify Recovery -> Reproduce Snapshot -> Inspect Audit):** **Can** be completed in the browser *once* endpoints, dependencies, and simulator scenario switches have been performed via CLI/`curl`.

---

## 3. Prioritized UX & Functional Gaps

### P0 — Browser-First Blockers (Force CLI Usage)
1. **No Simulator Control or Scenario Switcher (`P0`):** `arx sim start` runs separately from `arx serve` (`main.rs:298-309`), and there are no `/api/sim/*` routes or UI controls to inspect simulator health or switch among the 8 scenarios (`baseline`, `rename_name_to_display_name`, `required_field_removed`, `data_type_changed`, `default_value_changed`, `pagination_changed`, `rate_limited_429`, `service_unavailable503`, `semantic_meaning_changed`).
2. **No Endpoint Registration in API/UI (`P0`):** Missing `POST /api/endpoints` and UI form. A user starting with a clean database hits a dead end with all action buttons disabled.
3. **No Dependency Graph Registration in API/UI (`P0`):** Missing `POST /api/dependencies/nodes` and `POST /api/dependencies/edges` routes and UI forms, forcing CLI usage for `arx dependency register`.

### P1 — High-Impact Usability & Correctness Gaps
4. **Silent Fallback in "Verify Recovery on Latest Observation" (`P1`, `web/src/App.tsx:128,800`):** `latestObsJson = observations.find((o) => o.body_json)?.body_json` skips failed observations (`status_code: 503` or `SSRF_BLOCKED` where `body_json` is `null`) and silently tests recovery against an *older* 200 payload, which can mislead operators during an outage scenario.
5. **Missing Endpoint Column in Multi-Endpoint Tables (`P1`, `web/src/App.tsx:532-546,662-668`):** `Historical Impact Runs` and `Adapters` fetch across all endpoints, but neither table displays `endpoint_id`, making multi-service demos (Customer + Payment + Inventory) ambiguous.
6. **Dependency Nodes Never Rendered (`P1`, `web/src/App.tsx:86`):** `deps.nodes` is fetched from `/api/dependencies` and stored in state, but never displayed, hiding isolated/unrelated components and node criticality tiers (`P0..P3`).

### P2 — Medium Gaps (Observability & Control Completeness)
7. **No Baseline Fingerprint Inspector (`P2`):** Missing `GET /api/fingerprints` and UI summary of learned baseline fields/quantiles/sample counts.
8. **Hardcoded Sample `limit` (`P2`, `web/src/App.tsx:266,277,369,608`):** `limit: 3` (fingerprint) and `limit: 1` (diff/impact/propose) cannot be adjusted in the UI.
9. **No Adapter Lifecycle History View (`P2`):** `SqliteStore::list_adapter_history` is exposed in CLI (`arx adapter history`) but not in `/api/adapters/history` or Tab 3.
10. **Audit Table Missing Actor & Timestamp + No Outbox Flush Control (`P2`, `web/src/App.tsx:825-850`):** Tab 4 omits `actor` and `timestamp_utc_ms` columns and has no `Flush Outbox` action (`POST /api/audit/flush`) to retry `FAILED` entries.

### P3 — Polish & State Clarity
11. **Missing Empty States & Initial Load Indicator (`P3`):** Empty tables render bare headers with no explanatory empty-state message; initial `useEffect` fetch does not show a loading banner.
12. **Ephemeral `diffReport` & `reproducedRun` State (`P3`):** Stored only in component state (lost if cleared or reloaded).

---

## 4. Proposed Staged Implementation Plan (For Authorization)

- **Stage 7A — Simulator Integration & Onboarding API/UI (`P0`):**
  - Add `/api/sim/status` and `/api/sim/scenario` (proxying/controlling configured local simulator URLs, or optional `--with-simulator` flag on `arx serve`), `POST /api/endpoints`, `POST /api/dependencies/nodes`, and `POST /api/dependencies/edges`.
  - Add compact **Quick Demo Setup / Simulator Control**, **Register Endpoint**, and **Register Dependency Node/Edge** forms in the existing dark graphite UI without changing the visual identity.
- **Stage 7B — Observation, Fingerprints, Impact & Nodes Clarity (`P1`, `P2`, `P3`):**
  - Render `deps.nodes` alongside `deps.edges`, add `endpoint_id` columns to `Historical Impact Runs` and `Adapters`, add `GET /api/fingerprints` summary view, allow configurable observation `limit`, and add clean empty-state rows + initial loading indicator.
- **Stage 7C — Recovery Accuracy, Adapter History & Outbox Flush (`P1`, `P2`):**
  - Fix `latestObsJson` to check `observations[0]` strictly (warning clearly when the latest observation has no JSON body, e.g., HTTP 503), add `GET /api/adapters/history`, add `Actor`/`Timestamp` columns to Audit table, and add `POST /api/audit/flush`.
- **Stage 7D — Browser-First E2E Verification:**
  - Add `crates/arx-cli/tests/phase7_browser_first.rs` proving a complete clean-DB workflow using **only** `/api/*` HTTP calls (zero CLI setup commands), plus full `cargo fmt/check/test/clippy`, `npm run build`, and `scripts/demo_e2e.sh`.

---

*Note: Live interactive browser DOM execution remains unverified in this headless container without `chrome_devtools` MCP; all findings above are grounded in direct source inspection of `crates/arx-cli/src/api.rs`, `crates/arx-cli/src/main.rs`, `crates/arx-cli/src/simulator.rs`, and `web/src/App.tsx`.*
