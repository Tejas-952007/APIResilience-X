# APIResilience-X — Recovery Failure Verification Report

**Date:** 2026-12-27

---

## 1. Automated Verification Results

| Check | Command | Result | Details |
| --- | --- | --- | --- |
| Recovery Failure Regression Suite | `cargo test -p arx-cli --test recovery_failure_regression` (via `cargo test --workspace`) | **PASS** (exit 0) | 4/4 tests passed: clean `name -> display_name` synthesis, contaminated baseline `MISSING_FIELD_NO_SAFE_DEFAULT` rejection, actual field removal + incompatible type `HARD_BREAKING` rejection, and wrong-endpoint rejection |
| Full Rust Workspace | `cargo fmt --check && cargo check --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` | **PASS** (exit 0) | All crates, security suites, TUI tests, and API tests passed |
| Guided Academy & Recovery Wizard Tests | `cd web && npm run test:academy` | **PASS** (exit 0) | 7/7 tests passed (`engine.test.mjs` + `recoveryWizard.test.mjs`) |
| Frontend Build | `cd web && npm run build` | **PASS** (exit 0) | `tsc && vite build`, 51 modules transformed, `dist/assets/index-B_Nw_ln3.js` (`227.41 kB`) |
| End-to-End Demo | `./scripts/demo_e2e.sh` | **PASS** (exit 0) | All 9 steps passed (`47` audit entries) |

---

## 2. How to Recover the Live Local Environment (`cust-user-1`)
Because the running SQLite database currently holds the contaminated baseline (`fp-cust-user-1-6a554887a6c5` with `name` at 67% and `display_name` at 33%):
1. In **Simulator Management**, click **Reset** on Customer API (`baseline`).
2. In **API Observability**, click **Observe Now** (`cust-user-1`) to capture a clean baseline observation.
3. In **Drift Intelligence**, click **Save Baseline Fingerprint** (now automatically guarded against mixed schemas).
4. In **Simulator Management**, activate `rename_name_to_display_name` on Customer API.
5. In **API Observability**, click **Observe Now**, then in **Drift Intelligence** click **Run Drift Diff** (`SOFT_BREAKING`, `FieldRenamed: /name -> /display_name`), and proceed through **Adapter & Recovery** Stage 1–6.
