# Phase 4 Implementation Plan — Safe Adapter Synthesis, Regression Validation & Recovery

**Date:** 2026-12-26  
**Workspace:** `/home/tejas/APIResilience-X`  
**Authoritative Spec:** `docs/PROJECT_SPECIFICATION.md`, `docs/PHASE_3_IMPLEMENTATION_REPORT.md`, `docs/PHASE_3_5_INDEPENDENT_ALGORITHM_AUDIT.md`

---

## 1. Adapter Lifecycle & State Machine (`AdapterLifecycleState`)

```text
PROPOSED ──▶ VALIDATING ──▶ VALIDATED ──▶ AWAITING_APPROVAL ──▶ APPROVED ──▶ ACTIVE
   │             │              │                 │                 │           │
   ▼             ▼              ▼                 ▼                 ▼           ▼
REJECTED      REJECTED       REJECTED          REJECTED          REJECTED   ROLLED_BACK
```

- **Strict State Transition Invariants (SQLite `BEGIN IMMEDIATE` transactions):**
  - `PROPOSED -> VALIDATING -> VALIDATED` (or `REJECTED` on AST/safety failure).
  - `VALIDATED -> AWAITING_APPROVAL` (mandatory when Tier 1/Tier 2 or non-autonomous) or `APPROVED` only after explicit human approval (`approve` command/API) or verified Tier-0 regression pass.
  - **Activation Gate:** Only `APPROVED` adapters may transition to `ACTIVE`. `REJECTED` or `ROLLED_BACK` adapters can never be activated.
  - **Atomic Rollback:** `ACTIVE -> ROLLED_BACK` atomically restores the prior `previous_adapter_id` (if present) or clears the active pointer (`PassThrough`), never overwriting adapter history.

---

## 2. Safe Synthesis vs. Human Intervention / Rejection

| Drift Evidence | Synthesizable? | Safety Classification | Notes |
| :--- | :--- | :--- | :--- |
| Confident `FieldRenamed` (`sim >= 0.85, margin >= 0.12`) | **Yes** (`RenameField`) | `Tier0LosslessResponse` | Response-only lossless field remap (`new_path -> old_path`) |
| `EnvelopeChanged` (high overlap wrap/unwrap) | **Yes** (`UnwrapEnvelope` / `WrapEnvelope`) | `Tier0LosslessResponse` | Preserves inner fields |
| `TypeChanged` (`Int -> Float` lossless widening) | **Yes** (`CoerceChecked`) | `Tier0LosslessResponse` | Rejects `Float -> Int` or `Int -> String` |
| `StatusCodeChanged` (`2xx -> 2xx`) | **Yes** (`MapStatus`) | `Tier0LosslessResponse` | Rejects `4xx`/`5xx -> 2xx` |
| `DefaultValueChanged` / `Ambiguous` rename | **No auto-apply** | `Tier2HumanApprovalRequired` / `UnsafeRejected` | Requires explicit human approval |
| `NumericScaleShifted` (e.g. cents -> dollars), `AuthSchemeChanged`, `429`/`5xx`, `SchemaFieldRemoved` (no safe default) | **No (Rejected)** | `UnsafeRejected` | Fail-closed; high confidence never bypasses safety gates |

---

## 3. Pure-Data `TransformOp` Validator & Restricted Interpreter

- **Zero Arbitrary Code Execution:** No Rust/JS/Python/shell generation or `eval`.
- **AST Validator (`arx-adapter/src/validator.rs`):**
  - Enforces `op_count <= 256`, valid RFC 6901 pointers (`~0`/`~1`, no control chars, len `<= 512`), lossless coercions only, `2xx -> 2xx` status mapping, no duplicate destination pointers or cyclic renames, and blocks `InjectDefault` on sensitive/financial keys (`token`, `secret`, `password`, `amount`, `price`, `balance`, `role`, `is_admin`).
- **Restricted Interpreter (`arx-adapter/src/interpreter.rs`):**
  - Executes `TransformOp`s deterministically over `serde_json::Value` within `SandboxLimits` (`max_exec_ms = 50 ms`, `depth <= 64`), preserving all unaffected fields and failing closed on type mismatches.

---

## 4. Regression Validation & Audit

- **Regression Engine (`arx-adapter/src/regression.rs`):** Executes candidate `AdapterSpec` against baseline fixtures, drifted responses, missing optional fields, `null`s, nested JSON, empty arrays `[]`, large bounded payloads, `4xx`/`5xx` negative cases, and idempotence/determinism checks.
- **SQLite V4 Migration & Hash-Chained Audit (`arx-store`):** Persists `adapter_proposals`, `adapter_validations`, and `adapter_state_history` (append-only) and logs every lifecycle transition (`ADAPTER_PROPOSED`, `ADAPTER_VALIDATED`, `ADAPTER_APPROVED`, `ADAPTER_REJECTED`, `ADAPTER_ACTIVATED`, `ADAPTER_ROLLED_BACK`) to `JsonlAuditSink`.
