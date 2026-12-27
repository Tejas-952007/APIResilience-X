# K. Operator Handbook (Step-by-Step)

Follow this 17-step walkthrough from a clean environment to verified API recovery.

1. **Build & Migrate:**
   ```bash
   cargo build -p arx-cli
   cd web && npm install && npm run build && cd ..
   cargo run -p arx-cli -- migrate
   ```
2. **Start Simulated Services:** `cargo run -p arx-cli -- sim start` (starts `:9101`, `:9102`, `:9103`).
3. **Start Control Plane:** `cargo run -p arx-cli -- serve --listen 127.0.0.1:8080 --allow-local-http`.
4. **Open Console:** Visit `http://127.0.0.1:8080` (you can launch **Guided Academy** from the welcome modal or TopBar).
5. **Register Endpoint:** In **API Observability**, register `cust-user-1` (`GET /users/usr_1`, `http://127.0.0.1:9101`).
6. **Capture Baseline Observation:** Click **Observe Now** while Customer API is on `baseline`.
7. **Save Baseline Fingerprint:** In **Drift Intelligence**, click **Save Baseline Fingerprint**.
8. **Map Dependencies:** In **Dependency Topology**, add nodes (`cust-user-1`, `crm-sync`, `checkout-wf`) and edges (`READS_FIELD /name`).
9. **Introduce Drift:** In **Simulator Management**, activate `rename_name_to_display_name` on Customer API.
10. **Observe Drifted Response:** Return to **API Observability** and click **Observe Now**.
11. **Detect Drift:** In **Drift Intelligence**, click **Run Drift Diff** → verifies `SOFT_BREAKING` (`FieldRenamed /name <- /display_name`).
12. **Run Impact Analysis:** In **Impact Analysis**, click **Analyze Dependency Impact** → shows `UNPROTECTED` downstream nodes.
13. **Propose Adapter (Wizard Step 2):** Open **Adapter & Recovery** and click **Propose Adapter**.
14. **Validate Safety (Wizard Step 3):** Click **Validate Adapter Safety**.
15. **Run Regression (Wizard Step 4):** Click **Run Regression Tests** against `{"type":"object","required":["id","name","email"]}`.
16. **Human Approval & Activation (Wizard Steps 5–6):** Enter your `Actor` name, confirm **Approve**, confirm **Activate**, and click **Verify Live Recovery** → `"Your API compatibility issue has been recovered."`.
17. **Inspect Audit Proof:** Open **Audit & Evidence** to verify `AUDIT OK` and delivered `audit_outbox` records.
