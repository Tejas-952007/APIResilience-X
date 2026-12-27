# APIResilience-X — Phase 7A Security Report

**Scope:** `POST /api/endpoints` and Browser Endpoint Registration Form.

---

## 1. Security Decisions & Controls
1. **SSRF Enforcement Preserved:** `register_endpoint_handler` (`crates/arx-cli/src/api.rs`) calls `arx_probe::validate_outbound_url(&full_target, st.cfg.allow_insecure_http_local)` before persistence. Plaintext `http://` is rejected (`403 Forbidden`) by default; even with `--allow-local-http`, non-loopback private/metadata IPs (`169.254.169.254`, `10.0.0.0/8`) and embedded URL credentials remain blocked.
2. **Strict Input & Duplicate Handling:** `validate_identifier` restricts `endpoint_id` and `service_name` to `1..=64` ASCII `[A-Za-z0-9._-]` characters. `path_template` must start with `/` without whitespace or control chars. Duplicate `endpoint_id`s return `409 Conflict` rather than silently overwriting existing endpoint configurations.
3. **Authoritative Backend + Audit:** Client-side validation in `web/src/App.tsx` improves UX only; all security checks run authoritatively on the Rust backend, and every successful registration appends an `ENDPOINT_REGISTERED` entry to `arx-audit.jsonl`.

## 2. Known Limitations
- Interactive browser DOM testing of the form remains unverified in this headless environment (`chrome_devtools` MCP unavailable).
- Dependency graph registration and simulator control are deferred to subsequent Phase 7 sub-phases.
