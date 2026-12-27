# Impact Analysis Model — APIResilience-X (Phase 5)

## 1. Deterministic Propagation (`crates/arx-drift/src/impact.rs`)

1. **Direct Impact:** Matches `ExplainableDriftReport.explanations` (`classification != NonBreaking`) against edges targeting the drifted endpoint (`field_pointer` exact/prefix match or endpoint-wide `Consumes`).
   - `raw_impact_score = severity_weight * criticality_weight * access_mode_weight`.
2. **Adapter-Aware Protection:** Checks `verified_active_adapter` (only `ACTIVE`, `ValidationStatus::Passed`, `approval_actor.is_some()`, SHA-256 verified, and regression-backed):
   - `FULLY_PROTECTED`: All matched drift pointers covered by `TransformOp`s → `residual_impact_score = 0.0`.
   - `PARTIALLY_PROTECTED`: Subset covered → `residual_impact_score = raw * (uncovered / total)`.
   - `UNPROTECTED`: No verified active adapter covers the drift → `residual_impact_score = raw`.
   - `UNKNOWN`: Edge confidence `< 0.50`.
3. **Cycle-Safe Transitive Propagation:** Iterative `VecDeque` relaxation up to `MAX_HOPS = 16` along incoming `DependsOn`/`Calls`/`Consumes` edges with hop attenuation $\alpha = 0.70$, terminating deterministically even on cyclic graphs.
