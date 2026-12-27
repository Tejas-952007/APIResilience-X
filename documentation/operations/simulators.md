# K2. Simulator Services & All 8 Scenarios (`simulator.rs`)

**Source File:** `crates/arx-cli/src/simulator.rs`.

| Service | Port | Endpoints | Supported Scenarios |
| --- | --- | --- | --- |
| **Customer API** | `9101` | `GET /users`, `GET /users/:id` | `baseline`, `rename_name_to_display_name`, `required_field_removed`, `pagination_changed` |
| **Payment API** | `9102` | `GET /payments/:id`, `POST /payments` | `baseline`, `data_type_changed`, `default_value_changed`, `rate_limited429`, `semantic_meaning_changed` |
| **Inventory API** | `9103` | `GET /products`, `GET /products/:id` | `baseline`, `default_value_changed`, `pagination_changed`, `service_unavailable503` |

## Scenario Reference

1. `rename_name_to_display_name`: `name` → `display_name` (`SoftBreaking`, recoverable via `RenameField`).
2. `required_field_removed`: Removes `email` from `/users/:id` (`HardBreaking`, safely rejected).
3. `data_type_changed`: Changes `amount_cents` from integer `2500` to string `"2500"` (`HardBreaking`, rejected).
4. `default_value_changed`: Shifts `currency` (`USD` → `EUR`) or `stock_qty` (`0` → `-1`).
5. `pagination_changed`: Wraps `{items, page, total}` into `{data.records, meta.cursor}` (`EnvelopeChanged`).
6. `rate_limited429`: Returns `HTTP 429` with `Retry-After` header (`Operational`).
7. `service_unavailable503`: Returns `HTTP 503` outage (`Operational`).
8. `semantic_meaning_changed`: Shifts `amount` from cents (`2500`) to dollars (`25.00`) (`NumericScaleShifted`, `HardBreaking`, rejected).
