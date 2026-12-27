# Slide-by-Slide Content — APIResilience-X

---

## Slide 1 — Title & Product Introduction
### A. Purpose
Establish the project identity, problem domain, core mechanism, and live GitHub repository within 10 seconds.
### B. Final Slide Headline
APIResilience-X
### C. Exact Content
- **Eyebrow:** HACKWAVE 3.0 · PROBLEM STATEMENT 3 — THE INTERNET AFTER THE API
- **Title:** APIResilience-X
- **Subtitle:** An adaptive Rust runtime that detects undocumented API changes, maps downstream blast radius, and recovers compatibility safely with human-approved pure-data adapters.
- **Callout:** Live HTTP Probe → Behavioural Drift Diff → Dependency Impact → Pure-Data TransformOp Recovery → SHA-256 Audit
- **Link:** `https://github.com/Tejas-952007/APIResilience-X`
### D. Visual Layout
Dark `#0F172A` hero canvas; bold serif title on left 65%, clean geometric node-flow graphic on right 35%, callout pill at bottom.
### E. Required Diagram or Image
Native geometric hero visual (`_make_hero_visual`) + `BrandLogo`.
### F. Evidence Source
`README.md`, `docs/PROJECT_SPECIFICATION.md`, `Cargo.toml`.
### G. Speaker Notes
"Hi judges, I'm presenting APIResilience-X — an adaptive runtime written in safe Rust that protects applications when external APIs change without warning. Instead of crashing in production or guessing unsafe fixes, it observes live traffic, detects structural and operational drift, maps affected workflows, and applies human-approved pure-data adapters."
### H. Copy-Paste Package
- **Title:** `APIResilience-X`
- **Subtitle:** `An adaptive Rust runtime that detects undocumented API changes, maps downstream blast radius, and recovers compatibility safely with human-approved pure-data adapters.`
- **Key Takeaway:** `Live HTTP Probe → Behavioural Drift Diff → Dependency Impact → Pure-Data TransformOp Recovery → SHA-256 Audit`

---

## Slide 2 — The Problem: Silent Upstream Drift
### A. Purpose
Show why static OpenAPI specs and manual hotfixes fail when third-party APIs change silently.
### B. Final Slide Headline
Undocumented upstream API changes break downstream apps before anyone updates a spec
### C. Exact Content
- **Hero Stat:** `8` Real Drift & Outage Modes
- **Hero Label:** Tested end-to-end across Customer, Payment & Inventory APIs
- **Persona:** Backend & Platform Engineers
- **Points:**
  - Silent field renames (`name` → `display_name`) or deleted required fields crash consumers in production
  - Type & semantic shifts (`amount_cents` int → dollars float) corrupt financial data if blindly coerced
  - Operational failures (`HTTP 429` rate limits, `503` outages) require visibility without faking 200 responses
- **Source:** `Source: APIResilience-X Simulator Suite & Hyrum's Law (hyrumslaw.com)`
### D. Visual Layout
Asymmetric 40/60 split: oversized hero stat on left, 3 crisp pain points on right.
### E. Required Diagram or Image
None (high-contrast typography focal point).
### F. Evidence Source
`crates/arx-cli/src/simulator.rs`, `docs/SIMULATOR_GUIDE.md`.
### G. Speaker Notes
"Every modern app depends on external APIs. When an upstream team renames a field, changes cents to dollars, or starts returning 429 rate limits without updating docs, downstream apps break silently. Static OpenAPI linters only check files at build time — they cannot protect live runtime traffic."

---

## Slide 3 — Working Prototype: Control Plane & Live Telemetry
### A. Purpose
Prove the product is real and running with live KPIs, Risk-to-Recovery Journey, and 429/Latency graphs.
### B. Final Slide Headline
Live Graphite control plane surfaces 6 headline KPIs, 429 failures, and Risk-to-Recovery status
### C. Exact Content
- **Headline KPIs:** Monitored Dependencies, Degraded Dependencies, Detected Changes, Affected Components, Awaiting Approval, Verified Recoveries
- **Real-Time Graphs:** Observation Latency & Status Trend (2xx / 429 / 5xx dots), Blast-Radius Risk Score Trend (`0–100`), HTTP Status Breakdown
- **Signature Feature:** 5-step Risk-to-Recovery Journey for the selected endpoint
### D. Visual Layout
Upright device-framed live screenshot on left 62%; 3 concise capability bullets on right 38%.
### E. Required Diagram or Image
`SCREENSHOTS/01_overview_dashboard.png`
### F. Evidence Source
`web/src/views/OverviewView.tsx`, `crates/arx-cli/src/api.rs`.
### G. Speaker Notes
"This is our live React + TypeScript control plane backed by Axum and SQLite. It tracks 6 headline KPIs, plots real latency and HTTP 429 rate-limit spikes, and shows the exact Risk-to-Recovery Journey from observation to verified fix."

---

## Slide 4 — System Architecture
### A. Purpose
Show clean engineering boundaries, acyclic Rust workspace, and fail-closed security.
### B. Final Slide Headline
Six-crate acyclic Rust monolith with strict fail-closed security and zero unsafe code
### C. Exact Content
- **Nodes:**
  - `arx-probe`: Bounded HTTP/TLS + SSRF/DNS Guard + Depth-64 JSON (`Implemented`)
  - `arx-drift`: Behavioural Fingerprinter + 6-Dim Drift + Impact Engine (`Implemented`)
  - `arx-adapter`: Pure-Data `TransformOp` AST + SHA-256 + 7 Safety Gates (`Implemented`)
  - `arx-store`: SQLite WAL (`V1–V8`) + Atomic Outbox + Hash-Chained JSONL (`Implemented`)
  - `arx-cli` / `web`: 13 CLI Commands + Ratatui TUI + Axum API + React UI (`Implemented`)
- **Callout:** `unsafe_code = "forbid"` workspace-wide; zero `eval` or arbitrary script execution in adapters.
### D. Visual Layout
3-tier layered architecture flow (70% diagram, 30% callout).
### E. Required Diagram or Image
Native editable architecture nodes + `DIAGRAMS/01_system_architecture.svg`
### F. Evidence Source
`Cargo.toml`, `docs/CRATE_BOUNDARIES.md`.
### G. Speaker Notes
"The engine compiles to a single Rust binary from six acyclic crates with `unsafe_code = forbid`. `arx-probe` blocks SSRF and oversized payloads; `arx-drift` detects drift and computes blast radius; `arx-adapter` synthesizes pure-data `TransformOp` ASTs; `arx-store` persists everything in SQLite WAL with a hash-chained audit outbox."

---

## Slide 5 — Core Feature Trace: Safe Recovery in 6 Stages
### A. Purpose
Walk judges step-by-step through how `name -> display_name` is detected and recovered without unsafe automation.
### B. Final Slide Headline
End-to-end recovery translates `display_name` to `name` only after safety, regression, and human gates
### C. Exact Content
1. **Observe & Fingerprint:** Capture live HTTP JSON (`arx-probe`) and save baseline statistical fingerprint
2. **Detect Drift:** `BehaviouralDriftEngine` flags `SOFT_BREAKING` rename (`confidence=0.95`, `impact=59/100`)
3. **Map Blast Radius:** `ImpactAnalysisEngine` marks downstream `crm-sync` & `checkout-wf` `UNPROTECTED`
4. **Synthesize & Validate:** Generate pure-data `RenameField` AST sealed with canonical `artifact_sha256`
5. **Regression & Approve:** Verify against Consumer JSON Schema; require explicit actor-attributed human approval
6. **Activate & Verify:** Apply adapter live (`"name": "Ada Lovelace"`); blast radius drops `2 → 0` (`FULLY_PROTECTED`)
### D. Visual Layout
Horizontal/stepped 6-stage workflow trace with crisp numbered badges.
### E. Required Diagram or Image
`DIAGRAMS/02_recovery_lifecycle.svg`
### F. Evidence Source
`scripts/demo_e2e.sh`, `web/src/components/RecoveryWizard.tsx`, `crates/arx-adapter/`.
### G. Speaker Notes
"Here is the exact recovery trace. When Customer API renames `name` to `display_name`, we detect it with 0.95 confidence, identify the two unprotected downstream workflows, synthesize a pure-data `RenameField` rule, validate its SHA-256 hash, pass regression tests against the consumer schema, and activate only after explicit human approval."

---

## Slide 6 — Interactive Dependency Topology & Recovery Wizard
### A. Purpose
Showcase the interactive SVG topology graph and beginner-friendly 6-stage recovery UX.
### B. Final Slide Headline
Interactive dependency topology and 6-stage wizard make blast radius and recovery transparent
### C. Exact Content
- **Topology Map:** Real backend nodes & directed edges, radial/layered clusters, drift highlighting, adapter protection badges, inspector panel
- **Guided Recovery Wizard:** Plain-English before/after payload diff, safety checklist, confirmation banner, and Raw vs Recovered output proof
- **Guided Academy:** 7 action-aware onboarding missions synchronized with real backend state
### D. Visual Layout
Device-framed Topology + Recovery screenshot on left; 3 key operator benefits on right.
### E. Required Diagram or Image
`SCREENSHOTS/02_topology_and_recovery.png`
### F. Evidence Source
`web/src/components/TopologyGraph.tsx`, `web/src/components/RecoveryWizard.tsx`.
### G. Speaker Notes
"Operators don't have to guess what broke. The interactive Dependency Map highlights affected downstream services, and the 6-stage Recovery Wizard shows the exact field mismatch and recovered JSON side by side."

---

## Slide 7 — Verified Engineering & Safety Results
### A. Purpose
Present real, measured test and E2E verification numbers (zero fabricated metrics).
### B. Final Slide Headline
Verified across Rust tests, E2E drift recovery, and 100% unsafe-repair rejection
### C. Exact Content
- **Native Chart Metrics:**
  - `demo_e2e.sh` Stages Passed: `9 / 9` (`100%`)
  - Simulator Scenarios Classified: `8 / 8` (`100%`)
  - Unsafe Repairs Safely Rejected: `5 / 5` (`100%`)
  - Frontend Academy & Topology Tests: `12 / 12` (`100%`)
- **Key Proof Points:** Blast radius reduced `2 → 0` (`score 55 → 0`) after adapter activation; `required_field_removed` strictly rejected; `47` hash-chained audit entries recorded in E2E run.
- **Source:** `Source: cargo test --workspace, npm run test:academy, ./scripts/demo_e2e.sh (2026-12-27)`
### D. Visual Layout
Native editable PowerPoint column chart on left 62%; 3 verified summary KPIs on right 38%.
### E. Required Diagram or Image
Native editable PowerPoint column chart (`add_chart_slide`).
### F. Evidence Source
`docs/FINAL_PRODUCT_VERIFICATION_REPORT.md`, `task-1999` verification run.
### G. Speaker Notes
"Every claim in this deck is backed by automated tests we ran today: all 6 Rust crates pass `cargo test` and `clippy -D warnings`, all 12 frontend engine tests pass, and `demo_e2e.sh` proves blast radius drops from 55 to 0 after recovery while unsafe field removals are rejected 100% of the time."

---

## Slide 8 — Competitive Differentiation & Honest Limitations
### A. Purpose
Contrast APIResilience-X against existing approaches and demonstrate engineering honesty by stating current limitations.
### B. Final Slide Headline
Pure-data runtime recovery with fail-closed gates outperforms static linters and blind proxies
### C. Exact Content (Table)
| Approach | Limitation | APIResilience-X Advantage |
|---|---|---|
| **Static OpenAPI Linters** | Build-time only; misses undocumented runtime drift | Live HTTP probing + statistical fingerprinting |
| **API Gateways / Proxies** | Manual config/code redeploy; no semantic blast-radius graph | Automated `TransformOp` synthesis + persistent impact graph |
| **LLM Auto-Code-Gen** | Unbounded code execution risk; hallucinations | Pure-data AST, SHA-256 pinning, 7 unsafe gates, human approval |
| **Current Limitations (Honest)** | On-demand polling (no built-in daemon yet); public HTTPS/local HTTP (no auth secret-ref UI yet) | Clear roadmap to add background scheduler & env secret-refs |
### D. Visual Layout
Clean native editable 4-row × 3-column comparison table.
### E. Required Diagram or Image
Native editable PowerPoint table (`add_table_slide`).
### F. Evidence Source
`FINAL_PRESENTATION_PACKAGE/PROJECT_FEATURE_ANALYSIS.md`, `docs/MASTER_DOCUMENTATION_AUDIT.md`.
### G. Speaker Notes
"Unlike static linters that miss runtime changes or LLM code-gen that risks arbitrary execution, APIResilience-X uses a deterministic pure-data AST with SHA-256 verification. Honestly, we currently trigger polling on-demand and don't yet have a UI for Bearer auth secret-refs — both are clean next steps."

---

## Slide 9 — Multi-Surface Runtime Ecosystem
### A. Purpose
Show how Web UI, CLI, Ratatui TUI, Simulators, and SQLite Outbox fit together for developers and operators.
### B. Final Slide Headline
One unified Rust binary powers the Web Console, Ratatui TUI, 13-command CLI, and 3 Simulators
### C. Exact Content
- **Hub:** `arx` Core Runtime + SQLite WAL (`V1–V8`)
- **Spokes:**
  - **Web Console (`:8080`):** 9-view React + TypeScript workspace & Guided Academy
  - **Ratatui TUI (`arx tui`):** 8-tab terminal workspace with keyboard shortcuts
  - **CLI (`arx`):** 13 subcommands for CI/CD, scripting & E2E verification
  - **Simulators (`:9101–9103`):** Customer, Payment & Inventory (8 scenarios)
  - **Audit Outbox:** Cross-process `AuditFileLock` + SHA-256 JSONL chain
  - **Public HTTPS APIs:** SSRF-safe live monitoring for real external endpoints
### D. Visual Layout
Hub-and-spoke ecosystem map (`add_ecosystem_map`).
### E. Required Diagram or Image
Native editable hub-and-spoke map + `DIAGRAMS/03_ecosystem_map.svg`.
### F. Evidence Source
`crates/arx-cli/src/main.rs`, `crates/arx-cli/src/tui.rs`, `crates/arx-cli/src/simulator.rs`.
### G. Speaker Notes
"Everything runs from one Rust binary: operators can use the React Web Console, terminal engineers can use the 8-tab Ratatui TUI or 13 CLI commands, and teams can test safely against 3 built-in simulators before pointing at live public HTTPS APIs."

---

## Slide 10 — Engineering & Research Foundations
### A. Purpose
Ground the architecture in established software engineering principles and specifications (placed near the END per rules).
### B. Final Slide Headline
Grounded in contract-first evolution, RFC 6901 pointers, and deterministic sandboxing
### C. Exact Content
- **Hyrum's Law (Wright, 2017):** Observability of implicit behaviour drives why live traffic fingerprinting beats static docs (`https://www.hyrumslaw.com/`)
- **Expand & Contract API Migration (Osmani / Fowler):** Safe zero-downtime compatibility translation (`https://martinfowler.com/bliki/ParallelChange.html`)
- **RFC 6901 JSON Pointer (IETF, 2013):** Deterministic, segment-aware path addressing without wildcard ambiguity (`https://datatracker.ietf.org/doc/html/rfc6901`)
- **RFC 8259 & JSON Schema Draft 2020-12:** Strict depth-bounded JSON validation and regression gating (`https://json-schema.org/specification`)
### D. Visual Layout
Clean hairline bibliography list with clickable URLs.
### E. Required Diagram or Image
None (clean editorial bibliography).
### F. Evidence Source
`docs/agents/RESEARCH_AGENT_REPORT.md`, `docs/PROJECT_SPECIFICATION.md`.
### G. Speaker Notes
"Our design is grounded in Hyrum's Law — consumers depend on all observable behaviour, not just written specs — combined with Expand/Contract compatibility translation and strict RFC 6901 pointer validation."

---

## Slide 11 — Live Demo, Video Walkthrough & Repository
### A. Purpose
Give judges instant access to the live GitHub repository, recorded end-to-end video, and CLI/Web quickstart.
### B. Final Slide Headline
Explore the live code, 104-second E2E demo video, and one-command verification
### C. Exact Content
- **GitHub Repository:** `https://github.com/Tejas-952007/APIResilience-X`
- **Recorded E2E Video:** `demo/apiresilience-x-demo.mp4` (Web UI + 429 Graph + 6-Stage Recovery)
- **One-Command CLI Demo:** `./scripts/demo_e2e.sh`
- **QR Code:** Scannable QR linking directly to `https://github.com/Tejas-952007/APIResilience-X`
### D. Visual Layout
Dark `#0F172A` closing canvas with QR code on right, repo + demo links on left.
### E. Required Diagram or Image
`BACKGROUNDS/github_repo_qr.png`
### F. Evidence Source
`https://github.com/Tejas-952007/APIResilience-X`, `demo/apiresilience-x-demo.mp4`.
### G. Speaker Notes
"Thank you! You can scan this QR code to open the full Rust + React repository on GitHub, watch our 104-second live demo video, or run `./scripts/demo_e2e.sh` to reproduce every result locally. I'm happy to take your questions."
