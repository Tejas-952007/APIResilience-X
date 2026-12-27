# APIResilience-X — Phase 6.7 Adversarial Results

## 1. Live HTTP Actor Validation Matrix (`arx serve`)
- Tested `POST /api/adapters/{id}/{approve,reject,activate}` and `POST /api/adapters/rollback` with:
  - `{"actor": ""}` -> `400`
  - `{"actor": "   "}` -> `400`
  - `{}` (missing `actor`) -> `422`
  - `{"actor": "tejas\nadmin"}` -> `400`
  - `{"actor": "a"*65}` -> `400`
- Tested `{"actor": "  tejas  "}` -> `200 OK`; persisted `approval_actor == "tejas"` and audit log `actor == "tejas"`.

## 2. Concurrent Migration Matrix
- `20` simultaneous `arx migrate` processes on fresh DB: **20/20 `rc=0`**, `schema_migrations = [1, 2, 3, 4, 5, 6, 7, 8]`.
- Simultaneous `arx migrate` + `arx serve` on fresh DB: `migrate rc=0`, `serve` running cleanly.

## 3. Full Regression Suite
- `cargo fmt --check`: **exit 0**
- `cargo check --workspace`: **exit 0**
- `cargo test --workspace`: **exit 0** (**58 passed, 0 failed**)
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: **exit 0** (0 warnings)
- `cd web && npm run build`: **exit 0** (`tsc && vite build`)
- `./scripts/demo_e2e.sh`: **exit 0** (`47` hash-chained audit entries)
