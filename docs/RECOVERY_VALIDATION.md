# Recovery & Regression Validation — APIResilience-X (Phase 4)

## 1. Restricted Pure-Data Interpreter (`crates/arx-adapter/src/interpreter.rs`)

- Executes `TransformOp` ASTs deterministically over `serde_json::Value` in-process.
- Refuses non-2xx HTTP status codes (`apply_http` rejects `< 200` or `>= 300`).
- Enforces `SandboxLimits` (`max_ops = 256`, `max_exec_ms = 50 ms`).
- Preserves all unaffected JSON keys and guarantees idempotence (`apply(apply(x)) == apply(x)`).

## 2. Regression Test Engine (`crates/arx-adapter/src/regression.rs`)

Every candidate `AdapterProposal` is evaluated against:
1. `ast_validation`: Structural, pointer, coercion, and conflict checks.
2. `drifted_recovery_*`: Determinism, idempotence, and JSON Schema conformance on drifted responses.
3. `baseline_preservation_*`: Zero mutation on already-compliant baseline payloads.
4. Built-in edge fixtures: `null`s, empty arrays `[]`, nested objects, and ~32 KiB bounded payloads.
5. `negative_non_2xx_rejected`: Verifies `503` error responses are never masked.
