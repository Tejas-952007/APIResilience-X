# `TransformOp` Pure-Data AST Reference — APIResilience-X

All adapters are represented strictly as validated pure-data JSON ASTs (`crates/arx-core/src/models.rs`), never executable code.

| Operation | Parameters | Safety & Validation Rules (`crates/arx-adapter/src/validator.rs`) |
| :--- | :--- | :--- |
| `map_status` | `from: u16, to: u16` | Restricted to `200..=299 -> 200..=299`. Never masks `4xx`/`5xx`. |
| `unwrap_envelope` | `wrapper_key: String` | Non-empty, `<= 128` chars, no `/` or `..`, no conflict with `wrap_envelope`. |
| `wrap_envelope` | `wrapper_key: String` | Non-empty, `<= 128` chars, no `/` or `..`, no conflict with `unwrap_envelope`. |
| `rename_field` | `from_pointer, to_pointer` | Strict RFC 6901 pointers, no self-rename, no duplicate destinations, no cycles. |
| `coerce_checked` | `pointer, from_type, to_type` | Lossless only (`Int->Float`, `Int->String`, `Float->String`, `Bool->String`). Fails closed on runtime type mismatch. |
| `inject_default` | `pointer, default_value` | Forbidden on sensitive/financial pointers (`token`, `secret`, `password`, `auth`, `amount`, `price`, `balance`, `role`, `is_admin`, `permission`, `currency`). |
