# APIResilience-X — Recovery Failure Fix Report

**Date:** 2026-12-27  
**Preceded By:** `docs/RECOVERY_FAILURE_ROOT_CAUSE.md`

---

## 1. Security & Correctness Preserved
- `AdapterSynthesizer` (`crates/arx-adapter/src/synthesizer.rs`) and `structural.rs` (`crates/arx-drift/src/structural.rs`) were **not** weakened: `MISSING_FIELD_NO_SAFE_DEFAULT` and `HARD_BREAKING drift rejected by safety gate` remain enforced whenever a field is genuinely removed or lacks a proven lossless rename.

## 2. Exact Fixes Applied

| File | Change | Purpose |
| --- | --- | --- |
| `web/src/views/DriftView.tsx` | Added `hasMixedRecentSchemas(observations)` | Detects when the last 3 observations have differing JSON key sets (mixed baseline + drifted) and uses `limit: 1` instead of `limit: 3` when saving a baseline fingerprint, preventing accidental baseline contamination |
| `web/src/components/RecoveryWizard.tsx` | Fixed `runWizardAction` error propagation & added `explainRejectionInPlainEnglish` | Ensures backend rejections (e.g. `MISSING_FIELD_NO_SAFE_DEFAULT`) are captured and translated into plain-English explanations with missing-evidence guidance and one-click buttons (`Go to Drift Intelligence`, `Go to API Observability`, `Go to Simulator Management`) |
| `web/src/views/AdaptersView.tsx` & `web/src/App.tsx` | Passed `onNavigate` to `AdaptersView` / `RecoveryWizard` | Connects the recovery-guidance navigation buttons |
| `crates/arx-cli/tests/recovery_failure_regression.rs` | Created | Regression tests for clean `name -> display_name` rename synthesis, contaminated baseline rejection, true field removal + incompatible type rejection, and wrong-endpoint isolation |
| `web/tests/recoveryWizard.test.mjs` | Updated | Added assertion verifying Stage 2 `Next` stays blocked when synthesis fails (`proposal === null`) |
