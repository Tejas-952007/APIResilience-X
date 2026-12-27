# APIResilience-X — Judge Demo Runbook

## Option A: One-Command Automated CLI Demo
Run from the repository root:
```bash
./scripts/demo_e2e.sh
```
This builds `arx`, boots the 3 simulated services (`:19101`, `:19102`, `:19103`), registers endpoints and dependencies, captures baseline fingerprints, introduces `name -> display_name`, shows impact before (`score=55, blast=2`), validates/regresses/approves/activates an adapter, proves recovery (`"name": "Ada Lovelace"`, `score=0, blast=0`), and proves unsafe `required_field_removed` drift is safely rejected.

---

## Option B: Interactive Web Console Walkthrough
1. **Build the UI (already built in `web/dist`):**
   ```bash
   cd web && npm install && npm run build && cd ..
   ```
2. **Start the 3 simulated external services (Terminal 1):**
   ```bash
   cargo run -p arx-cli -- sim start
   ```
3. **Start the Control Plane & Web Console (Terminal 2):**
   ```bash
   cargo run -p arx-cli -- serve --listen 127.0.0.1:8080 --allow-local-http
   ```
4. **Register Customer API & Dependencies (Terminal 3):**
   ```bash
   ARX="cargo run -q -p arx-cli --"
   $ARX endpoint register --id cust-user-1 --service customer --path /users/usr_1 --base-url http://127.0.0.1:9101
   $ARX dependency register node --id cust-user-1 --kind EXTERNAL_ENDPOINT --name "Customer GET /users/{id}" --criticality P0 --endpoint-id cust-user-1
   $ARX dependency register node --id crm-sync --kind APP_COMPONENT --name "CRM Sync Worker" --criticality P1
   $ARX dependency register node --id checkout-wf --kind WORKFLOW --name "Checkout Flow" --criticality P0
   $ARX dependency register edge --id e-crm --from crm-sync --to cust-user-1 --relation READS_FIELD --pointer /name --evidence EXPLICIT_REGISTRATION --confidence 1.0
   $ARX dependency register edge --id e-wf --from checkout-wf --to crm-sync --relation DEPENDS_ON --evidence MANUAL_DECLARATION --confidence 0.95
   ```
5. **Open `http://127.0.0.1:8080` in your browser:**
   - **Tab 1 (Overview & Observation):** Click **Observe Now** (2–3x) -> **Save Baseline Fingerint**.
   - **Switch Simulator Scenario (Terminal 3):**
     ```bash
     curl -X POST http://127.0.0.1:9101/_sim/scenario -H "content-type: application/json" -d '{"scenario":"rename_name_to_display_name"}'
     ```
   - **Tab 1 -> Tab 2:** Click **Observe Now** -> **Run Drift Diff** -> **Analyze Dependency Impact** (shows `crm-sync` & `checkout-wf` `UNPROTECTED`).
   - **Tab 3 (Adapters & Recovery Proof):** Click **Propose Adapter** -> **Validate** -> **Regress** -> **Approve** -> **Activate** -> **Verify Recovery on Latest Observation** (shows `"name": "Ada Lovelace"` restored!).
   - **Tab 2:** Click **Analyze Dependency Impact** again (`FULLY_PROTECTED`, `0/100`), or **Reproduce** on the earlier run ID to prove immutable historical snapshots.
   - **Tab 4:** Inspect the SHA-256 hash-chained audit log and outbox table.
