# Problem Statement Traceability — HackWave 3.0 (PS3: The Internet After the API)

| Official requirement | Implemented feature | Code/documentation evidence | Status |
|---|---|---|---|
| **Monitor live external APIs (not just static specs)** | `arx-probe` live HTTP/JSON prober + SSRF/DNS guard + secret redaction | `crates/arx-probe/src/lib.rs`, `observer.rs`, `web/src/views/ObservabilityView.tsx` | `IMPLEMENTED` |
| **Learn behavioural baselines from traffic** | `BehaviourFingerprint` with `[*]` folding, quantiles, MAD, Shannon entropy | `crates/arx-drift/src/fingerprint.rs`, `POST /api/fingerprint` | `IMPLEMENTED` |
| **Detect undocumented structural, semantic & operational drift** | 6-dimension `BehaviouralDriftEngine` + noise filtering + `429`/`503` detection | `crates/arx-drift/src/structural.rs`, `semantic.rs`, `operational.rs`, `GET /api/diff` | `IMPLEMENTED` |
| **Understand application-wide downstream impact** | Persistent Dependency Graph (`V5–V7`), segment-aware RFC 6901 matching, `ImpactAnalysisEngine`, immutable snapshots | `crates/arx-drift/src/impact.rs`, `web/src/components/TopologyGraph.tsx`, `POST /api/impact/analyze` | `IMPLEMENTED` |
| **Safe, non-arbitrary compatibility recovery** | Deterministic pure-data `TransformOp` AST synthesizer + SHA-256 pinning + 7 unsafe-repair rejection gates | `crates/arx-adapter/src/synthesizer.rs`, `validator.rs`, `interpreter.rs` | `IMPLEMENTED` |
| **Regression validation & human-in-the-loop governance** | Consumer JSON Schema regression gate + mandatory actor-validated approval + `< 100 ms` rollback | `crates/arx-adapter/src/regression.rs`, `web/src/components/RecoveryWizard.tsx` | `IMPLEMENTED` |
| **Tamper-evident auditability & crash reliability** | SQLite WAL (`V1–V8`) + atomic `audit_outbox` + SHA-256 hash-chained `arx-audit.jsonl` | `crates/arx-store/src/audit.rs`, `migrations.rs`, `web/src/views/AuditView.tsx` | `IMPLEMENTED` |
| **Real-world multi-scenario demonstration** | 3 local HTTP simulators (`:9101–:9103`) with 8 controlled scenarios + `./scripts/demo_e2e.sh` + Web + TUI | `crates/arx-cli/src/simulator.rs`, `tui.rs`, `demo/apiresilience-x-demo.mp4` | `IMPLEMENTED` |
| **Continuous background auto-polling & auth secret-ref UI** | On-demand CLI/UI/API polling works; built-in background cron & Bearer token UI planned | `docs/MASTER_DOCUMENTATION_AUDIT.md`, `PROJECT_FEATURE_ANALYSIS.md` | `PLANNED` |
