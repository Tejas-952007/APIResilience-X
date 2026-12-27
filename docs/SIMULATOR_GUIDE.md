# Simulated Dependency Environment Guide — APIResilience-X

## 1. Simulated Services

Three independent local HTTP services (`crates/arx-cli/src/simulator.rs`):

| Service | Default Address | Endpoints |
| :--- | :--- | :--- |
| **Customer API** | `127.0.0.1:9101` | `GET /healthz`, `GET /users`, `GET /users/{id}`, `POST /_sim/scenario` |
| **Payment API** | `127.0.0.1:9102` | `GET /healthz`, `GET /payments/{id}`, `POST /payments`, `POST /_sim/scenario` |
| **Inventory API** | `127.0.0.1:9103` | `GET /healthz`, `GET /products`, `GET /products/{id}`, `POST /_sim/scenario` |

## 2. Controlled Change Scenarios

| Scenario Key | Target Service(s) | Behavior Change |
| :--- | :--- | :--- |
| `baseline` | All | Documented baseline JSON contracts |
| `rename` (`rename_name_to_display_name`) | Customer | `name` renamed to `display_name` |
| `remove_required` (`required_field_removed`) | Customer | `email` removed from `/users/{id}` |
| `type_change` (`data_type_changed`) | Payment | `amount_cents` changed from `2500` (int) to `"2500"` (string) |
| `default_change` (`default_value_changed`) | Payment, Inventory | `currency` `"USD"` → `"EUR"`; `stock_qty` `0` → `-1` |
| `pagination` (`pagination_changed`) | Customer, Inventory | `{items, page, total}` → `{data: {records}, meta: {cursor, has_more}}` |
| `429` (`rate_limited_429`) | Payment (`POST /payments`) | `HTTP 429 Too Many Requests` + `Retry-After: 30` |
| `503` (`service_unavailable_503`) | Inventory (`GET /products/{id}`) | `HTTP 503 Service Unavailable` |
| `semantic` (`semantic_meaning_changed`) | Payment | Valid JSON `amount: 25.00` (dollars instead of `2500` cents) |

## 3. CLI Demonstration Workflow

```bash
# Terminal 1: Start all 3 simulated services
cargo run -p arx-cli -- sim start --scenario baseline

# Terminal 2: Check simulator health
cargo run -p arx-cli -- sim health

# Register endpoints
cargo run -p arx-cli -- endpoint register \
  --id cust-user-1 --service customer --method GET \
  --path /users/usr_1 --base-url http://127.0.0.1:9101

# Observe baseline
cargo run -p arx-cli -- observe --endpoint-id cust-user-1 --allow-local-http

# Switch Customer API to rename scenario and observe again
curl -s -X POST http://127.0.0.1:9101/_sim/scenario \
  -H 'content-type: application/json' -d '{"scenario":"rename_name_to_display_name"}'
cargo run -p arx-cli -- observe --endpoint-id cust-user-1 --allow-local-http

# List & inspect observations
cargo run -p arx-cli -- observations list --endpoint-id cust-user-1 --limit 10
cargo run -p arx-cli -- observations inspect --id <observation_id>
```
