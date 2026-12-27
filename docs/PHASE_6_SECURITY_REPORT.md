# APIResilience-X — Phase 6 Security Report

**Scope:** Control Plane API (`/api/*`), Static UI Serving, and Demo Safety Controls.

---

## 1. Security Guarantees Preserved
1. **SSRF & Local HTTP Opt-In:** `arx serve` keeps `allow_insecure_http_local = false` by default; local simulator demos require explicit `--allow-local-http` (or `ARX_ALLOW_INSECURE_HTTP_LOCAL`).
2. **No Bypass of Adapter Safety Gates:** `/api/adapters/*` uses the exact same `AdapterSynthesizer`, `validate_adapter_spec`, `RegressionEngine` (with explicit consumer JSON schema), `transition_adapter_state` (requiring `Passed` validation, bound regression, and explicit `actor`), and `verify_active_adapter_ready` + `RestrictedTransformInterpreter` as the CLI.
3. **Static Asset Path Traversal Protection:** `ui_asset_handler` (`crates/arx-cli/src/api.rs`) rejects `..`, `/`, and `\` in `:file` parameters before reading from `web/dist/assets`.
4. **Tamper-Evident Audit Chain:** Every API-triggered observation, impact analysis, proposal, validation, regression, approval, activation, and rollback is recorded in `arx-audit.jsonl` with SHA-256 hash chaining.

## 2. Residual Limitations
- `arx serve` is designed for local single-operator/demo use (`127.0.0.1`) and does not implement multi-user RBAC/OIDC on `/api/*`.
- Phase 5.9 operational notes (stale `.jsonl.lock` on `SIGKILL`; `30s` `STALE_IN_FLIGHT_MS` on partial batch failure) remain documented.
