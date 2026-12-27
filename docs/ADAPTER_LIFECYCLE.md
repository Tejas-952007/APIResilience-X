# Adapter Lifecycle & Governance — APIResilience-X (Phase 4)

## 1. State Machine (`AdapterLifecycleState`)

Every adapter proposal follows an append-only, transactionally enforced lifecycle (`crates/arx-store/src/sqlite.rs`):

- `PROPOSED` → `VALIDATING` → `VALIDATED` → (`AWAITING_APPROVAL` →) `APPROVED` → `ACTIVE`
- Any pre-activation state (`PROPOSED`, `VALIDATING`, `VALIDATED`, `AWAITING_APPROVAL`, `APPROVED`) may transition to `REJECTED` (terminal).
- `ACTIVE` → `ROLLED_BACK` (via explicit `rollback` or supersession by a newer `ACTIVE` adapter).

## 2. CLI Workflow

```bash
# 1. Propose an adapter from drift evidence
cargo run -p arx-cli -- adapter propose --endpoint-id cust-user-1

# 2. Validate TransformOp AST
cargo run -p arx-cli -- adapter validate --id <adapter_id>

# 3. Run regression suite
cargo run -p arx-cli -- adapter regress --id <adapter_id>

# 4. Explicitly approve and activate
cargo run -p arx-cli -- adapter approve --id <adapter_id> --actor tejas --note "Verified rename"
cargo run -p arx-cli -- adapter activate --id <adapter_id> --actor tejas

# 5. Apply active adapter to a changed JSON payload
cargo run -p arx-cli -- adapter apply --endpoint-id cust-user-1 \
  --json '{"id":"usr_1","display_name":"Ada Lovelace","email":"ada@example.com"}'

# 6. Roll back if needed & inspect immutable history
cargo run -p arx-cli -- adapter rollback --endpoint-id cust-user-1 --actor tejas --reason "revert"
cargo run -p arx-cli -- adapter history --endpoint-id cust-user-1
```
