# Development Setup — APIResilience-X

## Prerequisites (Verified on Ubuntu 24.04.5 LTS `x86_64`)

- **Rust Toolchain:** `rustc >= 1.80` (verified with `rustc 1.100.1`, `cargo 1.100.1`, `rustfmt 1.11.0`, `clippy 0.1.100`)
- **C Compiler (for `rusqlite` bundled SQLite):** `gcc` (verified with `gcc 13.3.0`)
- **No OpenSSL dev headers required:** `reqwest` uses `rustls-tls`.

## Common Commands

```bash
# Format check
cargo fmt --check

# Type-check entire workspace
cargo check --workspace

# Run all unit & integration tests
cargo test --workspace

# Run strict Clippy lints
cargo clippy --workspace --all-targets --all-features -- -D warnings

# Initialize SQLite database & run migrations
cargo run -p arx-cli -- --db-path data/arx.db migrate

# Start the HTTP health server
cargo run -p arx-cli -- --db-path data/arx.db --audit-dir audit serve --listen 127.0.0.1:8080

# Verify health endpoints
curl -s http://127.0.0.1:8080/healthz
curl -s http://127.0.0.1:8080/readyz
```

## Environment Variables

- `ARX_DB_PATH` (default: `data/arx.db`)
- `ARX_AUDIT_DIR` (default: `audit`)
- `ARX_LISTEN_ADDR` (default: `127.0.0.1:8080`)
- `ARX_LOG_FORMAT` (`pretty` or `json`, default: `pretty`)
- `RUST_LOG` (standard `tracing` filter, e.g. `info,arx_cli=debug`)
