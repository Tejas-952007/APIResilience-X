# Verified Benchmarks & Live Demo Evidence — APIResilience-X

All metrics below were directly executed and verified on `2026-12-27`:

- **Rust Workspace Verification (`cargo test --workspace`, `clippy -D warnings`, `fmt --check`):** `PASS` (exit `0`, zero warnings, `unsafe_code = "forbid"`).
- **Frontend Verification (`cd web && npm run test:academy && npm run build`):** `12/12` unit tests passed (`engine.test.mjs`, `recoveryWizard.test.mjs`, `topology.test.mjs`), `53` Vite modules built cleanly.
- **Full E2E Script (`./scripts/demo_e2e.sh`):** `9/9` stages passed:
  - Rename drift (`name` → `display_name`) detected as `SOFT_BREAKING` (`confidence=0.95`, `impact=59/100`).
  - Pre-adapter blast radius: `overall_impact_score=55`, `blast_radius_count=2` (`crm-sync`, `checkout-wf` `UNPROTECTED`).
  - Post-adapter recovery: `"name": "Ada Lovelace"` restored; `overall_impact_score=0`, `blast_radius_count=0` (`FULLY_PROTECTED`).
  - Unrecoverable `required_field_removed` drift safely rejected (`MISSING_FIELD_NO_SAFE_DEFAULT`).
  - `47` SHA-256 hash-chained audit entries persisted.
- **Recorded Video Demo:** `demo/apiresilience-x-demo.mp4` (`104.5s`, `1920x1080` H.264 MP4) showing Overview 6 Headline KPIs, `429` operational failure graphs, Topology Map, 6-Stage Recovery Wizard, and Audit Chain.
