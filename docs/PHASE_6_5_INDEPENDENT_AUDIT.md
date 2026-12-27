# APIResilience-X — Phase 6.5 Independent Product, API & Security Audit

**Audit Mode:** Strictly read-only on production source code (`crates/`, `web/`). Zero source edits made; Phase 7 not started.

---

## 1. API Security & Lifecycle Audit

| Area | Check | Classification | Evidence |
| --- | --- | --- | --- |
| Static Asset Serving | Path traversal (`GET /assets/..%2F..%2FCargo.toml`) | **PASS** | Returned HTTP `400` (`api.rs:716-718` rejects `..`, `/`, `\`). |
| HTTP Method & Parsing | Wrong method (`GET /api/observe`), malformed JSON (`{bad`), missing endpoint | **PASS** | Returned `405`, `400`, `404` respectively. |
| Request Body Size | Oversized JSON (>2 MiB to `POST /api/adapters/apply`) | **PASS** | Returned `413 Payload Too Large` (Axum default `DefaultBodyLimit`). |
| Local HTTP & SSRF | `POST /api/observe` targeting `http://169.254.169.254` with `--allow-local-http` | **PASS** | Recorded `outcome: "SSRF_BLOCKED"`, `status_code: null` (`crates/arx-probe/src/lib.rs:34-46` restricts local HTTP to `127.0.0.1` / `localhost` / `::1`). |
| Lifecycle Gates | Approve before validate, approve without regression, activate without approval | **PASS** | All three returned `400 Bad Request`. |
| Artifact Integrity | Tampered `artifact_sha256` in SQLite before `POST /api/adapters/apply` | **PASS** | Returned `400 Bad Request` (`active adapter SHA-256 mismatch`). |
| Empty Actor Check (`AUD-6.5-01`) | `POST /api/adapters/:id/approve` with `{"actor": ""}` | **FAIL** | Returned `200 OK` and persisted `approval_actor = Some("")`; `api.rs` does not validate non-empty `actor`. |
| Concurrent Cold Migration (`AUD-6.5-02`) | `arx migrate` and `arx serve` started simultaneously on a fresh DB | **FAIL** | `arx serve` exited `1` with `UNIQUE constraint failed: schema_migrations.version` (`migrations.rs:285-305` checks `already_applied` outside `BEGIN IMMEDIATE`). |

---

## 2. Frontend Product & Demo Audit

| Area | Check | Classification | Evidence |
| --- | --- | --- | --- |
| Backend Data Fidelity | All KPIs, tables, drift, impact, adapters, and audit logs fetched from `/api/*` | **PASS** | Inspected `web/src/App.tsx`; zero hardcoded demo data. |
| UX Polish (`AUD-6.5-03`) | Confirmation prompts for Approve/Activate/Reject/Rollback; loading label; dedicated historical badge | **CONDITIONAL PASS** | Buttons fire immediately without confirmation dialog; busy state only disables buttons; `reproducedRun` renders raw JSON without dedicated banner. |
| Static UI Serving | `GET /` and `GET /assets/index-*.{js,css}` from `arx serve` | **PASS** | `200 OK`, `159,267` bytes JS, `3,520` bytes CSS. |
| Live Browser DOM (`AUD-6.5-04`) | Interactive headless browser click-through (`chrome_devtools` MCP) | **NOT VERIFIED** | `chrome_devtools` MCP server unavailable in this headless container (`DevToolsActivePort` missing). |
| Full E2E Demo (`scripts/demo_e2e.sh`) | Clean DB + 3-service simulator + recovery + unsafe rejection | **PASS** | Exit `0`, `47` audit entries, `score=55 -> 0`, `required_field_removed` rejected. |
