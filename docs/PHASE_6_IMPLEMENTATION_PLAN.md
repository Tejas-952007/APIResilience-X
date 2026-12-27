# APIResilience-X — Phase 6 Implementation Plan
## Product Integration & Judge-Ready Demonstration

**Authorization:** GO for Phase 6 (Post-Phase 5.9 Audit).  
**Scope:** End-to-end product integration (Axum Control Plane API, React + TypeScript Operator Console, reproducible CLI/UI demo runbook) preserving all Phase 1–5.9 security and correctness guarantees.

---

## 1. Architecture Integration

1. **Backend Control Plane (`crates/arx-cli/src/api.rs`, `crates/arx-cli/src/lib.rs`):**
   - Extend `AppState` with `allow_insecure_http_local: bool`, `json_max_depth: usize`, `audit_path: PathBuf`, and `BoundedHttpClient`.
   - Expose `/api/*` REST endpoints backed strictly by real `SqliteStore`, `ApiObserver`, `FingerprintBuilder`, `BehaviouralDriftEngine`, `ImpactAnalysisEngine`, `AdapterSynthesizer`, `RegressionEngine`, `verify_active_adapter_ready`, and `JsonlAuditSink`.
   - Enforce all existing safety gates: SSRF policy, bounded HTTP streaming, JSON depth 64, SHA-256 artifact integrity, regression-bound approval, and fail-closed `adapter apply`.
   - Serve built static frontend assets from `web/dist` (when present) via `arx serve` so the entire product runs from one process or via Vite dev proxy.

2. **Operator Web Console (`web/` — React + TypeScript + Vite):**
   - Intentional high-contrast SRE telemetry UI (dark graphite `#0C1017`, crisp `1px` hairlines, monospace identifiers/pointers/hashes, single amber `#D97706` accent, semantic emerald/crimson status indicators; zero AI-template gradients, blobs, or fake metrics).
   - Views covering all 10 demonstration steps:
     1. **Overview & Simulator Control**: Live system health, audit chain verification status, endpoint registry, simulator scenario switcher, and real HTTP `Observe` / `Fingerprint` / `Diff` actions.
     2. **Drift & Dependency Impact**: Explainable drift table, downstream dependency impact findings (`raw` vs `residual` score, `ProtectionStatus`, unaffected nodes), and one-click `Reproduce Snapshot` verification.
     3. **Adapter Lifecycle & Recovery Proof**: Pure-data `TransformOp` AST viewer, `artifact_sha256`, `Validate` / `Regress` / `Approve` / `Reject` / `Activate` / `Rollback` controls, and side-by-side raw vs recovered response proof (plus safe rejection of unrecoverable/unsafe drift).
     4. **Audit & Outbox Evidence**: Hash-chained `arx-audit.jsonl` entries + `audit_outbox` state table.

3. **Judge-Ready Demo Runbook & Script (`scripts/demo_e2e.sh`, `docs/DEMO_RUNBOOK.md`):**
   - Clean-setup, deterministic script exercising all 10 acceptance criteria plus unsafe recovery rejection (`required_field_removed`).

---

## 2. Documented Residual Phase 5.9 Reliability Limitations
- **Stale `.jsonl.lock` after `SIGKILL`:** `AuditFileLock` (`crates/arx-store/src/audit.rs`) uses `O_CREAT | O_EXCL` without automatic PID-based lock stealing; an abrupt `SIGKILL` mid-append requires manual removal of `arx-audit.jsonl.lock`.
- **Partial Batch `IN_FLIGHT` Delay:** If an earlier row in a multi-row `flush_audit_outbox` batch fails, remaining claimed rows wait `STALE_IN_FLIGHT_MS` (`30s`) before reclamation.

---

## 3. Verification Plan
1. Rust integration tests for the new `/api/*` Axum endpoints (`crates/arx-cli/tests/phase6_api.rs`).
2. Frontend TypeScript typecheck & production build (`npm run build` in `web/`).
3. Clean-DB end-to-end execution of `scripts/demo_e2e.sh` against the live simulator.
4. Full workspace verification (`cargo fmt --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`).
