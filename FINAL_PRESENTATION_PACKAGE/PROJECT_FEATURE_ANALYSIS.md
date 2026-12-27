# Project Feature Analysis — APIResilience-X

Every feature below is classified strictly from inspected source code, CLI output, and test runs.

| Feature | Status | Implementation Location | Evidence & Judge Value |
|---|---|---|---|
| **1. SSRF-Safe Live HTTP Probing** | `IMPLEMENTED` + `TESTED` | `crates/arx-probe/src/lib.rs`, `observer.rs` | Blocks private IPv4/IPv6/NAT64/link-local/metadata IPs, DNS rebinding, redirect loops, >10MB bodies, >64 JSON depth; redacts headers & URL secrets. |
| **2. Behavioural Fingerprinting** | `IMPLEMENTED` + `TESTED` | `crates/arx-drift/src/fingerprint.rs` | Canonical `[*]` array folding (max depth 32), nearest-rank `p50/p95/p99`, MAD, Shannon entropy ephemeral-ID tagging, enum sketches, pagination/error envelopes. |
| **3. Multi-Dimensional Drift Engine** | `IMPLEMENTED` + `TESTED` | `crates/arx-drift/src/structural.rs`, `semantic.rs`, `operational.rs`, `compatibility.rs` | Detects structural, semantic, and operational drift (`429`/`503`/latency), filters noise, scores `NON_BREAKING` → `HARD_BREAKING` with confidence. |
| **4. Persistent Dependency Graph & Blast Radius** | `IMPLEMENTED` + `TESTED` | `crates/arx-drift/src/impact.rs`, `crates/arx-store/src/sqlite.rs` | Directed graph (`CONSUMES`, `DEPENDS_ON`, `READS_FIELD`, etc.), segment-aware RFC 6901 matching, diamond protection lattice, immutable `ImpactRunSnapshot` reproduction. |
| **5. Pure-Data `TransformOp` Adapter Synthesis** | `IMPLEMENTED` + `TESTED` | `crates/arx-adapter/src/synthesizer.rs`, `validator.rs`, `interpreter.rs` | Deterministic AST (`RenameField`, `CopyField`, `SetDefault`, etc.), zero `eval`/shell/code-gen, SHA-256 artifact integrity pinning, 7 unsafe-repair rejection gates. |
| **6. Regression Gate & Human Approval Lifecycle** | `IMPLEMENTED` + `TESTED` | `crates/arx-adapter/src/regression.rs`, `crates/arx-cli/src/api.rs` | Requires Consumer JSON Schema + baseline fixtures; enforces `PROPOSED` → `VALIDATED` → `REGRESSION_PASSED` → `APPROVED` (actor-validated) → `ACTIVE` + atomic rollback. |
| **7. Tamper-Evident Audit Chain & Outbox** | `IMPLEMENTED` + `TESTED` | `crates/arx-store/src/audit.rs`, `migrations.rs` | SQLite ACID `audit_outbox` + cross-process `AuditFileLock` + idempotent `_outbox_id` delivery to SHA-256 hash-chained `audit/arx-audit.jsonl`. |
| **8. Built-In 3-Service Simulator (8 Scenarios)** | `IMPLEMENTED` + `TESTED` | `crates/arx-cli/src/simulator.rs` | Customer (`:9101`), Payment (`:9102`), Inventory (`:9103`); supports rename, removed field, type change, scale change, default change, pagination, `429`, `503`. |
| **9. Graphite + Burnt Orange Web Workspace** | `IMPLEMENTED` + `TESTED` | `web/src/views/*.tsx`, `web/src/components/*.tsx` | 9 views, interactive SVG Topology Map, 6-stage Recovery Wizard, 7-mission Guided Academy, 6-KPI Overview + Risk-to-Recovery Journey + 429 Status Charts + Troubleshooting Docs. |
| **10. CLI + Ratatui TUI** | `IMPLEMENTED` + `TESTED` | `crates/arx-cli/src/main.rs`, `tui.rs` | 13 CLI subcommands + 8-tab interactive terminal workspace (`arx tui`). |
| **11. Background Auto-Polling Scheduler** | `NOT IMPLEMENTED` | — | Observations are currently triggered on-demand (UI, HTTP API, CLI, or external cron). |
| **12. Upstream Auth Header / Vault Ref UI** | `NOT IMPLEMENTED` | — | Public HTTPS & local simulators work out-of-the-box; Bearer/API-key secret-ref injection UI is a future roadmap item. |
