# APIResilience-X — Phase 7D Design Audit
## Graphite + Burnt Orange Enterprise Developer Workspace

**Mode:** READ-ONLY Design Audit. No application source files, backend APIs, or business logic were modified.

---

## 1. Installed Skill Audit
Reviewed local installed design and accessibility skills (no external skills installed):
- `frontend-design` (`/home/tejas/.gemini/config/plugins/frontend-design/skills/frontend-design/SKILL.md`): Enforces deliberate palette/typography grounding, rejects SaaS-card/gradient/eyebrow cliches, requires clear hierarchy, active-voice microcopy, and purposeful motion only on user actions.
- `ux-ui` (`/home/tejas/.gemini/config/plugins/web-design/skills/ux-ui/SKILL.md`): Enforces single-purpose views, progressive disclosure, keyboard/ARIA accessibility, `44x44px` minimum touch targets on mobile, and responsive `375px` / `768px` / `1024px` / `1440px` layouts.
- `web-design` (`/home/tejas/.gemini/config/plugins/web-design/skills/web-design/SKILL.md`): Reinforces disciplined spacing rhythm, typography scale (`H1 > H2 > Body > Label`), and WCAG AA contrast.
- `a11y-debugging` (`/home/tejas/.gemini/config/plugins/chrome-devtools-plugin/skills/a11y-debugging/SKILL.md`): Guides semantic HTML, focus rings, ARIA labels, and contrast checks.

---

## 2. Existing UI & Architecture Audit (`web/src/App.tsx`, `web/src/styles.css`)
- **Stack:** React 18.3.1 + TypeScript 5.6.3 + Vite 5.4 (`web/package.json`), single-file monolith `web/src/App.tsx` (~1,380 lines) + `web/src/styles.css`.
- **Current Strengths:**
  - Zero fake data: all views read/write live `/api/*` endpoints (`overview`, `sim/*`, `endpoints`, `observe`, `observations`, `fingerprint`, `diff`, `dependencies`, `impact/*`, `adapters/*`, `audit`).
  - Destructive action confirmation (`pendingConfirm`), `HISTORICAL SNAPSHOT REPRODUCTION` banner, and safe `apiJson` text-then-parse error handling are already implemented.
- **Current UX & Structural Weaknesses:**
  1. **Monolithic 4-Tab Packing:** Tab 1 (`Overview & Observation`) packs KPIs, Simulator Management, Live Observation, Register Endpoint, and Registered Endpoints into one long scroll; Tab 2 packs Drift, Impact Findings, Node/Edge Forms, Nodes Table, Edges Table, and Historical Runs.
  2. **No Visual Topology:** Dependencies are shown only as flat HTML tables (`deps.nodes`, `deps.edges`); directed propagation paths (`Endpoint -> Component -> Workflow`), drift highlights, and adapter protection shields cannot be visually traced.
  3. **Known Minor Polish Gaps (from Phase 7 Audit):** `latestObsJson` (`observations.find(o => o.body_json)`) falls back past failed 503 observations; `Historical Impact Runs` and `Adapters` tables lack `endpoint_id` columns; `Audit Log` lacks `actor` and `timestamp` columns and a `Flush Outbox` button.
  4. **Componentization:** All views live in one `App.tsx` file instead of modular domain components (`TopologyGraph.tsx`, `NavRail.tsx`, `AdapterWorkbench.tsx`, etc.).

---

## 3. Final Design System: **GRAPHITE + BURNT ORANGE**

### 3.1 Color Tokens & Verified WCAG Contrast
| Token | Hex / Value | Role | Contrast Verified |
| --- | --- | --- | --- |
| `--bg-canvas` | `#18191C` | Primary Graphite workspace canvas | Base |
| `--bg-recessed` | `#1E2025` | Code blocks, JSON payloads, SVG graph canvas | Base |
| `--bg-surface` | `#25272D` | Elevated panels, table headers, inspector drawer | Base |
| `--bg-hover` | `#2E3138` | Interactive row/nav hover state | Base |
| `--accent` | `#F07836` | Burnt Orange primary CTA, active rail indicator, focus ring | `6.23:1` (AA on `#18191C`), `5.29:1` (AA on `#25272D`) |
| `--accent-hover` | `#F68B50` | Primary CTA hover | — |
| `--accent-tint` | `rgba(240, 120, 54, 0.14)` | Selected nav item / highlighted node halo | — |
| `--text-primary` | `#F4E8DC` | Warm White headings, body, primary values | `14.58:1` (AAA on `#18191C`), `12.38:1` (AAA on `#25272D`) |
| `--text-muted` | `#9CA3AF` | Muted Grey metadata, table headers, secondary labels | `6.92:1` (AA on `#18191C`), `5.88:1` (AA on `#25272D`) |
| `--text-on-accent` | `#18191C` | Text inside Burnt Orange primary buttons | `6.23:1` (AA) *(Warm White `#F4E8DC` on `#F07836` is `2.34:1` FAIL — forbidden)* |
| `--border-subtle` | `#30333B` | `1px` panel/table hairlines | — |
| `--border-strong` | `#3F434E` | Input borders, active dividers | — |
| `--focus-ring` | `2px solid #F07836` | Keyboard `:focus-visible` outline (`2px` offset) | High visibility |

### 3.2 Semantic Status Colors (Strictly Distinct from Burnt Orange)
- **Healthy / Protected / Active / Passed:** `#22C55E` border, `#86EFAC` text (`12.52:1` AAA on `#18191C`), `rgba(34, 197, 94, 0.12)` tint.
- **Warning / SoftBreaking / Partial / Ambiguous:** `#EAB308` border, `#FDE047` text (`13.33:1` AAA on `#18191C`), `rgba(234, 179, 8, 0.12)` tint.
- **Critical / HardBreaking / Unprotected / Rejected / Offline:** `#EF4444` border, `#FCA5A5` text (`9.26:1` AAA on `#18191C`), `rgba(239, 68, 68, 0.12)` tint.
- **Historical / Snapshot / Info:** `#38BDF8` border, `#7DD3FC` text (`10.54:1` AAA on `#18191C`), `rgba(56, 189, 248, 0.12)` tint.

### 3.3 Typography, Spacing & Elevation
- **Sans (`--font-sans`):** `Inter, system-ui, -apple-system, sans-serif` (`14px` base, `20px` page title, `15px` section title, `12px` labels).
- **Mono (`--font-mono`):** `JetBrains Mono, ui-monospace, SFMono-Regular, monospace` (`12px–13px` for pointers, SHA-256 digests, run IDs, HTTP statuses, JSON payloads).
- **Spacing & Radius:** `4px` base grid (`8px`, `12px`, `16px`, `24px`); restrained `6px` radius on panels/inputs/buttons (no pill-everything or `24px` bubble cards). Flat elevation using `1px solid var(--border-subtle)` and surface stepping (`#18191C` -> `#25272D`), no heavy drop shadows.

---

## 4. Proposed Product Experience & Information Architecture

Google AI Studio-inspired **left-rail developer workspace** (`220px` collapsible left rail + sticky `52px` top context bar with Endpoint Selector, Audit Chain pill, and Refresh + focused main canvas):

```
+-------------------------------------------------------------------+
| APIResilience-X   Endpoint: [cust-user-1 v]  Audit: OK (#47) [Ref]|
+----------------+--------------------------------------------------+
| > Overview     |  Active View Workspace                           |
|   Topology     |  (Clean single-purpose panels, tables, or        |
|   Observability|   interactive SVG Dependency Topology +          |
|   Drift Intel  |   side-by-side Inspector Drawer)                 |
|   Impact       |                                                  |
|   Adapters     |                                                  |
|   Simulator    |                                                  |
|   Audit        |                                                  |
+----------------+--------------------------------------------------+
```

1. **Overview:** System KPIs, endpoint summary, active incidents/drifts, and quick links into Topology / Adapters.
2. **Dependency Topology:** Interactive SVG graph of `deps.nodes` + `deps.edges` with node/edge inspector drawer and inline Add Node / Add Edge forms.
3. **API Observability:** Endpoint registration form, Registered Endpoints table, Live `Observe Now` trigger, and Observations table (highlighting latest status accurately without falling back past 503 errors).
4. **Drift Intelligence:** `Save Baseline Fingerprint`, `Run Drift Diff`, compatibility verdict, and explainable pointer-level drift table.
5. **Impact Analysis:** `Analyze Dependency Impact`, direct & transitive blast-radius table, unaffected nodes, Historical Runs table (with `Endpoint` column), and `HISTORICAL SNAPSHOT REPRODUCTION` viewer.
6. **Adapter & Recovery:** Consumer schema input, Proposals table (with `Endpoint` column), inline confirmation banner for Approve/Activate/Reject/Rollback, and side-by-side Raw vs Recovered payload proof.
7. **Simulator Management:** Customer, Payment, and Inventory service cards/table, `ONLINE`/`OFFLINE` state, `baseline` vs active fault indicator, scenario selector, Activate, and Reset.
8. **Audit & Evidence:** Hash-chained `arx-audit.jsonl` entries (including `Actor` & `Timestamp`) and `audit_outbox` status table.

---

## 5. Interactive Dependency Graph Design (Real Backend Data Only)

- **Data Sources:** Strictly `GET /api/dependencies` (`nodes`, `edges`), `GET /api/diff` (active drift pointers), and latest `ImpactAnalysisRun` (`findings`, `unaffected_node_ids`, `protection_status`).
- **Deterministic Layered Layout (Pure SVG + TypeScript, zero external graph bloat):**
  - **Layer 0 (Right/Upstream):** `EXTERNAL_ENDPOINT`, `API_OPERATION`, `JSON_FIELD_PATH`
  - **Layer 1 (Middle):** `SERVICE_MODULE`, `APP_COMPONENT`, `ADAPTER_VERSION`
  - **Layer 2 (Left/Downstream):** `WORKFLOW`, `CONSUMER`
  - Directed SVG `<path>` edges with `<marker>` arrowheads pointing from consumer -> dependency (`from_node_id -> to_node_id`), labeled with `relation` + `field_pointer`.
- **Visual Semantics:**
  - **Drifted Endpoint:** `#EF4444` / `#EAB308` ring when `diffReport` has breaking findings.
  - **Node Protection Ring:** `FULLY_PROTECTED` (`#22C55E` + shield icon), `PARTIALLY_PROTECTED` (`#EAB308`), `UNPROTECTED` (`#EF4444`), `UNAFFECTED` (`#30333B` muted).
  - **Interactive Inspection:** Clicking any node or edge opens a right-hand **Inspector Panel** showing its exact backend fields (`node_id`, `kind`, `criticality`, `raw_impact_score`, `residual_impact_score`, `protection_status`, `rationale`, or edge `evidence_kind`, `evidence_ref`, `confidence`, `first_observed_ms`).

---

## 6. Phased Implementation Plan (Awaiting Approval)

- **Stage 7D-1 (Design Tokens & App Shell):** Extract `web/src/styles/tokens.css` (Graphite + Burnt Orange) and `NavRail` + `TopBar` layout, splitting `App.tsx` into modular views under `web/src/views/` and `web/src/components/`.
- **Stage 7D-2 (Interactive Dependency Topology):** Build `web/src/components/TopologyGraph.tsx` (deterministic layered SVG + node/edge inspector drawer) wired to real `/api/dependencies`, `/api/diff`, and `/api/impact/history` data.
- **Stage 7D-3 (8-View Polish & Accessibility):** Wire all 8 views, fix `latestObsJson` 503 fallback, add `Endpoint` columns to Impact History & Adapters, add `Actor`/`Timestamp` to Audit, verify keyboard focus & `44x44px` mobile targets, and run `npm run build` + full Rust verification.

**STOPPING HERE:** Awaiting your explicit approval before beginning Phase 7D implementation.
