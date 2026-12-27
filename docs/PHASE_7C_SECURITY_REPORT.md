# APIResilience-X — Phase 7C Security Report

**Scope:** `/api/sim/*` Control Routes and Browser Simulator Management.

---

## 1. Security Controls Verified
1. **No Arbitrary URLs from Browser:** Browser requests to `POST /api/sim/scenario` and `POST /api/sim/reset` accept only `service_id` (`"customer" | "payment" | "inventory"`) and `scenario`. Target URLs are server-configured via `SimTargets`.
2. **Loopback-Only Control Channel:** `validate_loopback_sim_url` (`crates/arx-cli/src/api.rs`) enforces `validate_outbound_url(..., true)` AND requires `host_str()` to be `127.0.0.1`, `localhost`, or `::1`, returning `403 Forbidden` for any non-loopback target (verified with `http://169.254.169.254` in `phase7c_simulator_unavailable_and_loopback_policy_are_enforced`).
3. **Allowlisted Service & Scenario Validation:** Unknown `service_id`s, unknown `scenario`s, and cross-service unsupported scenarios (e.g., `service_unavailable503` on `customer`) are rejected with `400 Bad Request`.
4. **Bounded Timeouts & Redirect Policy:** `sim_http_client()` enforces `1500ms` request timeout, `800ms` connect timeout, and `Policy::none()` (no redirects).
5. **Audit Trail:** Every scenario activation (`SIMULATOR_SCENARIO_CHANGED`) and reset (`SIMULATOR_SCENARIO_RESET`) is recorded in `arx-audit.jsonl` with SHA-256 hash chaining.

## 2. Known Limitations
- Interactive browser DOM click-through remains unverified in this headless container (`chrome_devtools` MCP unavailable).
- `arx sim start` remains a separate process from `arx serve`; if simulators are not running, `GET /api/sim/services` cleanly reports `OFFLINE` (`reachable: false`) and `POST /api/sim/*` returns `503 Service Unavailable`.
