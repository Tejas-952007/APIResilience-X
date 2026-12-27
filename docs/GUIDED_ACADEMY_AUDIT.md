# APIResilience-X — Guided Academy Audit

**Date:** 2026-12-27  
**Audited Files:** `web/src/components/GuidedAcademy.tsx`, `web/src/App.tsx`, `web/src/components/TopBar.tsx`, `web/src/components/NavRail.tsx`, `web/src/views/*.tsx`, `web/src/styles.css`.

---

## 1. Identified Defects & UX Gaps

1. **Disabled Target Deadlock in Mission 1 (`ObservabilityView.tsx`):**
   - `Observe Now` (`data-tour="observe-now"`) is disabled when `selectedEp` is empty, while the `Register Upstream Endpoint` form below has no `data-tour` target and is not highlighted. First-time users on a clean database cannot click the highlighted button.
2. **Mission 5 Cross-View Ambiguity (`DriftView.tsx` vs `ImpactView.tsx`):**
   - Mission 5 points to `analyze-impact` on the `Impact Analysis` view while instructing the user to *"Run 'Run Drift Diff' in Drift Intelligence, then click 'Analyze Dependency Impact' here"* without highlighting `run-drift-diff` or reminding the user to observe the drifted API first.
3. **Auto-Advance & Restart Bug (`GuidedAcademy.tsx`):**
   - `newlyCompleted` immediately advances `stepIndex` on render whenever `isComplete(context)` is true. On a populated database, clicking `Restart` immediately jumps past already-satisfied missions instead of letting the user step through and verify them.
4. **`Skip` vs `Exit` Conflation:**
   - The `Skip` button currently sets `active: false` (exiting the tour) instead of skipping to the next mission without marking the current mission complete.
5. **No `scrollIntoView` & Potential Card/Target Overlap:**
   - `measure()` does not scroll off-screen targets into view, and `.academy-card` is fixed to bottom-right (`right: 16px; bottom: 16px`) where it can overlap controls near the bottom-right of the viewport. Missing targets (`spotRect === null`) produce no guidance.
6. **In-Memory `hasFingerprintSaved` Lost on Refresh (`App.tsx`):**
   - `hasFingerprintSaved` is stored only in React state and resets to `false` on page reload.
7. **Unversioned `localStorage` Schema (`arx.academy.v1`):**
   - `loadSaved()` does not validate `completedIds` element types/bounds (`1..=7`), `stepIndex` range (`0..6`), or a schema version field.
8. **Missing `data-tour` Attributes:**
   - `register-endpoint`, `run-drift-diff`, and `verify-recovery` lack `data-tour` hooks.
9. **No Automated Unit Tests for the Step Engine:**
   - Mission ordering, required-action enforcement, failed API non-completion, persistence recovery, and human-approval boundaries had no automated tests.

---

## 2. Corrective Architecture Plan
1. Extract a pure, testable step engine (`web/src/academy/engine.ts`) separating mission definitions, state transitions (`advance`, `back`, `skip`, `restart`, `exit`, `reconcile`), and versioned `localStorage` persistence (`arx.academy.v2`) from UI presentation.
2. Add missing `data-tour` attributes (`register-endpoint`, `run-drift-diff`, `verify-recovery`) and dynamic `scrollIntoView` + non-overlapping card positioning + missing-target fallback guidance.
3. Enforce real backend verification before `Next` unlocks (never mark a mission complete on failed API calls or button clicks alone, and never auto-approve/auto-activate adapters).
4. Add unit tests in `web/src/academy/engine.test.ts` executed via `tsc` + `node --test`.
