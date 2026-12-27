# APIResilience-X — Phase 6.7 Independent Verification Audit

**Audit Mode:** Strictly read-only on production source code (`crates/`, `web/`). Zero source edits made; Phase 7 not started.

---

## 1. Actor Validation (`AUD-6.5-01`) — **VERIFIED / PASS**
- **Code Inspected:** `crates/arx-cli/src/api.rs:64-85` (`validate_actor`), applied in `adapter_approve_handler`, `adapter_reject_handler`, `adapter_activate_handler`, and `adapter_rollback_handler`.
- **Adversarial Verification:** Tested all 4 endpoints (`approve`, `reject`, `activate`, `rollback`) against live `arx serve` with `""`, `"   "`, missing `actor`, `"tejas\nadmin"`, and 65-char string -> all 20 requests rejected with HTTP `4xx` (`400` / `422`). Tested `"  tejas  "` -> normalized to `"tejas"` in both `approval_actor` and `arx-audit.jsonl` entries (`ADAPTER_APPROVED`, `ADAPTER_ACTIVATED`, `ADAPTER_ROLLED_BACK`).
- **Library Note:** `SqliteStore::transition_adapter_state` assumes callers (`arx-cli` / `api.rs`) validate non-empty `actor` strings.

---

## 2. Concurrent Migration Serialization (`AUD-6.5-02`) — **VERIFIED / PASS**
- **Code Inspected:** `crates/arx-store/src/migrations.rs:295-343` (`TransactionBehavior::Immediate` acquired before `CREATE TABLE IF NOT EXISTS schema_migrations` and `already_applied` check).
- **Adversarial Verification:**
  - `20` simultaneous `arx migrate` processes against a fresh DB -> **20/20 exited `0`**, `schema_migrations = [1..8]`.
  - Simultaneous `arx migrate` + `arx serve` against a fresh unmigrated DB -> `migrate` exited `0`, `serve` started and stayed running with zero duplicate-migration errors.

---

## 3. Frontend Confirmation UX & Historical Banner (`AUD-6.5-03`) — **CODE VERIFIED / INTERACTIVE BROWSER NOT VERIFIED**
- **Code Inspected (`web/src/App.tsx`):**
  - `pendingConfirm` intercepts **Approve**, **Activate**, **Reject**, and **Rollback Active**, displaying target adapter/endpoint, actor, and consequence with **Confirm** and **Cancel** buttons; `disabled={busy}` prevents duplicate submissions; `Working...` banner displays during in-flight requests; `notice` banner displays backend errors.
  - `reproducedRun` renders a dedicated **HISTORICAL SNAPSHOT REPRODUCTION** banner (`badge warn`) with `run_id`, ISO UTC timestamp, and `live_graph=UNCHANGED`; fresh runs do not render this banner.
- **Limitation:** Live interactive browser click-through remains **NOT VERIFIED** because `chrome_devtools` MCP is unavailable in this headless container (`tsc && vite build` passed cleanly).
