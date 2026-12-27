# Documentation Source Map — APIResilience-X

| Information needed | Actual file to use | Relevant section | Why it matters |
|---|---|---|---|
| **Workspace crates & Rust dependencies** | `Cargo.toml` | `[workspace]` & `[workspace.dependencies]` | Confirms 6-crate structure, `unsafe_code = "forbid"`, and exact crate versions (`axum`, `ratatui`, `rusqlite`, `reqwest`). |
| **Crate boundaries & acyclic DAG** | `docs/CRATE_BOUNDARIES.md` | `Dependency DAG` & `Crate Responsibilities` | Authoritative proof of modular monolith architecture and zero circular dependencies. |
| **Project vision, algorithms & invariants** | `docs/PROJECT_SPECIFICATION.md` | Sections 1–6 | Authoritative Phase 0 spec for fingerprinting, drift dimensions, compatibility lattice, impact scoring, and security invariants. |
| **Current implemented codebase & API routes** | `docs/MASTER_DOCUMENTATION_AUDIT.md` | Sections 1–4 | Most up-to-date audit of all 6 crates, SQLite V1–V8 (18 tables), 20+ Axum routes, and 9 React views. |
| **Final verification & test evidence** | `docs/FINAL_PRODUCT_VERIFICATION_REPORT.md` | Section 2 (`Automated Verification Evidence`) | Verified pass/fail results for `cargo test`, `clippy`, `npm run build`, `demo_e2e.sh`, and honest boundaries. |
| **Live E2E demo steps** | `docs/DEMO_RUNBOOK.md` | Option A & Option B | Exact commands and UI sequence for live judge demonstrations. |
| **Literature & skill/research landscape** | `docs/agents/RESEARCH_AGENT_REPORT.md` | Sections 1–3 | Grounded research on contract-first evolution, Hyrum's Law, and expand/contract API migrations. |
| **UI design system & KPI framework** | `web/src/styles/tokens.css`, `web/src/views/OverviewView.tsx` | Palette tokens & 6 Headline KPIs | Ensures presentation matches the actual Graphite (`#18191C`) + Burnt Orange (`#F07836`) product UI. |
| **CLI command surface** | `./target/debug/arx --help` | `Commands` output | Verified list of all 13 CLI subcommands + `tui`. |
