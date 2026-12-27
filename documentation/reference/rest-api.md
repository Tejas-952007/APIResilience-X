# I. REST API Reference (`crates/arx-cli/src/api.rs`)

All `/api/*` routes are served by Axum (`arx serve`). Unless stated otherwise, requests and responses use `application/json` and errors return `{"error": "<sanitized message>"}`.

---

## 1. Health & Overview

| Method | Path | Purpose | Status Codes |
| --- | --- | --- | --- |
| `GET` | `/healthz` | Process liveness check | `200` |
| `GET` | `/readyz` | SQLite connectivity & migration readiness | `200`, `503` |
| `GET` | `/api/overview` | Counts (`endpoints_count`, `dependency_nodes_count`, `dependency_edges_count`, `impact_runs_count`, `adapters_count`, `active_adapters_count`), `audit_chain_verified`, `audit_chain_seq`, outbox counts | `200` |

## 2. Simulator Control (Loopback-Only)

| Method | Path | Request Body | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/sim/services` | — | Lists Customer, Payment, Inventory reachability & active scenarios |
| `POST` | `/api/sim/scenario` | `{"service_id":"customer","scenario":"rename_name_to_display_name"}` | Switches a simulator scenario (validated against allowlist) + audit event |
| `POST` | `/api/sim/reset` | `{"service_id":"all"}` | Resets one or all simulators to `baseline` |

## 3. Endpoints, Observations, Fingerprints & Drift

| Method | Path | Request / Query | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/endpoints` | — | Lists registered endpoints |
| `POST` | `/api/endpoints` | `{"endpoint_id","service_name","method","path_template","base_url"}` | Validates SSRF policy & registers endpoint (`201`, `400`, `409`) |
| `POST` | `/api/observe` | `{"endpoint_id":"cust-user-1"}` | Executes live SSRF-guarded HTTP observation (`200`, `404`, `502`) |
| `GET` | `/api/observations` | `?endpoint_id=...&limit=10` | Lists persisted observations |
| `POST` | `/api/fingerprint` | `{"endpoint_id":"cust-user-1","limit":3}` | Builds & saves `BehaviourFingerprint` |
| `GET` | `/api/diff` | `?endpoint_id=cust-user-1&limit=1` | Computes `ExplainableDriftReport` against latest baseline |

## 4. Dependency Graph & Impact Analysis

| Method | Path | Request / Query | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/dependencies` | — | Returns `{ "nodes": [...], "edges": [...] }` |
| `POST` | `/api/dependencies/nodes` | `{"node_id","kind","name","criticality","endpoint_id"}` | Registers/updates a node (`201`) |
| `POST` | `/api/dependencies/edges` | `{"edge_id","from_node_id","to_node_id","relation","field_pointer","evidence_kind","evidence_ref","confidence"}` | Registers a directed edge (`201`, rejects self-loops & missing nodes) |
| `POST` | `/api/impact/analyze` | `{"endpoint_id":"cust-user-1","limit":1}` | Runs `ImpactAnalysisEngine`, persists snapshot & outbox |
| `GET` | `/api/impact/history` | `?limit=20` | Lists historical `ImpactAnalysisRun`s |
| `POST` | `/api/impact/reproduce` | `{"run_id":"..."}` | Reproduces historical run from immutable snapshot |

## 5. Adapter Lifecycle & Recovery

| Method | Path | Request Body | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/adapters` | `?endpoint_id=...` | Lists proposals enriched with regression reports |
| `POST` | `/api/adapters/propose` | `{"endpoint_id":"cust-user-1","limit":1}` | Synthesizes pure-data `TransformOp` proposal |
| `POST` | `/api/adapters/:id/validate` | — | Verifies canonical SHA-256 & `SandboxLimits` |
| `POST` | `/api/adapters/:id/regress` | `{"schema":{...}}` | Runs `RegressionEngine` against consumer schema & fixtures |
| `POST` | `/api/adapters/:id/approve` | `{"actor":"tejas"}` | Validates non-empty actor & binds approval to regression + SHA-256 |
| `POST` | `/api/adapters/:id/reject` | `{"actor":"tejas","note":"..."}` | Permanently marks proposal `REJECTED` |
| `POST` | `/api/adapters/:id/activate` | `{"actor":"tejas"}` | Atomically activates approved adapter |
| `POST` | `/api/adapters/rollback` | `{"endpoint_id":"cust-user-1","actor":"tejas","note":"..."}` | Deactivates current active adapter & restores prior version |
| `POST` | `/api/adapters/apply` | `{"endpoint_id":"cust-user-1","payload":{...}}` | Applies active adapter after re-verifying SHA-256 |

## 6. Audit

| Method | Path | Query | Purpose |
| --- | --- | --- | --- |
| `GET` | `/api/audit` | `?limit=40` | Returns `chain_verified`, `chain_seq`, `entries`, and `outbox` |
