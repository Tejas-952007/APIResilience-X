# APIResilience-X — Phase 7B Security Report

**Scope:** `POST /api/dependencies/nodes`, `POST /api/dependencies/edges`, and Browser Graph Forms.

---

## 1. Security Controls Verified
1. **Referential & Provenance Integrity:** `register_dependency_node_handler` verifies referenced `endpoint_id`s exist before insertion; `register_dependency_edge_handler` verifies both `from_node_id` and `to_node_id` exist, rejects self-loops, enforces RFC 6901 pointer syntax (`validate_rfc6901_pointer`), and preserves `SqliteStore::validate_edge_evidence_tx` checks (`OBSERVED_RUNTIME_ACCESS` requires persisted `observation_id`, `ADAPTER_TRANSFORMATION` requires persisted `adapter_id`).
2. **Logical Edge Uniqueness & Duplicate Protection:** Duplicate `node_id` and `edge_id` return `409 Conflict`; duplicate logical edges under distinct `edge_id`s are rejected (`400 Bad Request`) by `V7` `idx_dep_edges_logical_unique`.
3. **Transactional Audit Outbox & Consistent JSON Errors:** Node and edge creations use `upsert_dependency_node_audited` / `upsert_dependency_edge_audited` + `flush_audit_outbox` so graph mutations and audit intent commit atomically in SQLite. Unmatched routes return structured JSON `404` via `api_fallback_handler`, and `apiJson` safely parses response bodies without masking HTTP error codes.

## 2. Known Limitations
- Interactive browser DOM testing remains unverified in this headless container (`chrome_devtools` MCP unavailable).
- Simulator control and Phase 7C/7D enhancements are deferred until separate authorization.
