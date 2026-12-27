# Observation Data Model — APIResilience-X (Phase 2)

## 1. Domain Model (`crates/arx-core/src/models.rs`)

### `ObservationOutcome`
- `SUCCESS` — 2xx/3xx response with valid bounded JSON (or empty body)
- `HTTP_ERROR` — 4xx/5xx status code
- `TIMEOUT` — Request or DNS resolution exceeded timeout
- `NETWORK_ERROR` — Socket drop, TLS failure, or transport error
- `SSRF_BLOCKED` — Rejected by URL/DNS SSRF policy
- `PAYLOAD_TOO_LARGE` — Exceeded `max_probe_body_bytes` or `json_max_depth`
- `MALFORMED_JSON` — Unparseable JSON body

### `ApiObservation` (`schema_version = 1`)
- `observation_id`, `endpoint_id`, `service_name`, `method`
- `request_url_redacted` (credentials and sensitive query params redacted)
- `request_profile` (`BTreeMap<String, String>`)
- `status_code: Option<u16>`, `content_type: Option<String>`
- `sanitized_headers` (explicit allowlist only)
- `body_json: Option<Value>` (depth-bounded and secret-redacted), `body_truncated: bool`
- `latency_ms: u64`, `observed_at_ms: i64`
- `outcome: ObservationOutcome`, `error_class: Option<String>`, `error_message: Option<String>`

## 2. SQLite Migration V2 (`crates/arx-store/src/migrations.rs`)

Added `observations` table with `observation_id TEXT PRIMARY KEY`, foreign key `endpoint_id REFERENCES endpoints(endpoint_id) ON DELETE CASCADE`, indexed columns (`status_code`, `latency_ms`, `observed_at_ms`, `outcome`, `error_class`), `payload_json`, and index `idx_observations_endpoint_time(endpoint_id, observed_at_ms DESC)`.
