# APIResilience-X — Phase 6.5 Security Test Results

## 1. Adversarial Live HTTP API Tests (`arx serve --allow-local-http`)
- `GET /assets/..%2F..%2FCargo.toml` -> `400`
- `GET /api/observe` -> `405`
- `POST /api/observe` with `{malformed` -> `400`
- `POST /api/observe` with `{"endpoint_id":"nonexistent"}` -> `404`
- `POST /api/adapters/apply` with `>3 MiB` payload -> `413`
- `POST /api/observe` on `http://169.254.169.254/latest/meta-data/` -> `200` with `outcome="SSRF_BLOCKED"`, `status_code=null`
- `POST /api/adapters/{id}/approve` before validate -> `400`
- `POST /api/adapters/{id}/approve` without regression -> `400`
- `POST /api/adapters/{id}/activate` without approval -> `400`
- `POST /api/adapters/{id}/approve` with `{"actor": ""}` -> **`200` (`AUD-6.5-01` FAIL)**
- `POST /api/adapters/apply` after tampering `artifact_sha256` in SQLite -> `400` (`SHA-256 mismatch`)
- `10` parallel `POST /api/observe` requests -> `{200}` (all 10 succeeded)
- `GET /api/audit?limit=50` -> `200`, `chain_verified=true`, `entries=20`

## 2. Full Verification Suite
- `cargo fmt --check`: **exit 0**
- `cargo check --workspace`: **exit 0**
- `cargo test --workspace`: **exit 0** (**58 passed, 0 failed**)
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: **exit 0**
- `cd web && npm run build`: **exit 0** (`tsc && vite build`)
- `./scripts/demo_e2e.sh`: **exit 0** (`47` hash-chained audit entries)
