# APIResilience-X — Mission 6 UX Audit
## Beginner-Friendly Adapter Recovery Redesign

**Date:** 2026-12-27  
**Audited Files:** `web/src/components/GuidedAcademy.tsx`, `web/src/views/AdaptersView.tsx`, `web/src/academy/engine.ts`, `crates/arx-cli/src/api.rs`.

---

## 1. Current UX & Learning Gaps in Mission 6

1. **All Technical Operations Exposed Simultaneously:**
   - `AdaptersView.tsx` renders `Propose Adapter`, `Rollback Active`, `Actor`, `Consumer JSON Schema`, `TransformOps` JSON, `artifact_sha256`, and 5 row buttons (`Validate`, `Regress`, `Approve`, `Activate`, `Reject`) all at once without stage progression.
2. **Unexplained Terminology for First-Time Operators:**
   - Beginners see `TransformOp`, `AST`, `SHA-256`, `TIER_0_SAFE`, `SOFT_BREAKING`, `Regression Gate`, and `LIFECYCLE_STATE` without plain-English explanations of what the adapter actually does or why each gate exists.
3. **No Concrete Before/After Payload Translation Explanation:**
   - `TransformOps` is displayed as raw JSON (e.g., `[{"RenameField":{"from":"/display_name","to":"/name"}}]`) instead of showing the actual before/after payload transformation (`display_name -> name`) and explaining that the adapter translates the new upstream response back to the format expected by existing consumers.
4. **Raw Lifecycle States Without Friendly Stage Labels:**
   - Lifecycle enums (`PROPOSED`, `VALIDATING`, `VALIDATED`, `REGRESSION_PASSED`, `AWAITING_APPROVAL`, `APPROVED`, `ACTIVE`, `ROLLED_BACK`) are shown as uppercase tokens without plain-English status descriptions.
5. **No Dedicated Recovery Completion Summary:**
   - After activation, `AdaptersView` requires a separate click on `Verify Recovery on Latest Observation` in a lower panel, with no unified completion summary showing original drift, adapter translation, validation, regression, human approval, activation status, and recovered JSON.

---

## 2. Six-Stage Recovery Wizard Architecture

1. **Stage 1 — Understand the API Compatibility Problem:** Explains the detected drift (e.g. `{"name":"Ada Lovelace"}` -> `{"display_name":"Ada Lovelace"}`) and why an adapter is needed.
2. **Stage 2 — Review the Proposed Adapter:** Triggers `Propose Adapter` (if not yet proposed) and translates `TransformOps` into plain-English mappings (`display_name -> name`) with expandable `Technical details` (AST + `artifact_sha256`).
3. **Stage 3 — Validate Adapter Safety:** Runs `/api/adapters/:id/validate`, explaining that the system checks AST bounds, pointer safety, and SHA-256 integrity (no arbitrary code execution).
4. **Stage 4 — Run Regression Tests:** Runs `/api/adapters/:id/regress` against the Consumer JSON Schema and baseline fixtures, showing actual pass/fail counts.
5. **Stage 5 — Review and Approve the Adapter:** Displays validation + regression evidence, requires explicit human confirmation (`Approve`), and **never** auto-approves.
6. **Stage 6 — Activate and Verify Recovery:** Requires explicit human confirmation (`Activate`), then runs `/api/adapters/apply` on the latest observation to display the **Recovery Completion Screen** (`"Your API compatibility issue has been recovered."`) or a clear failure explanation.
