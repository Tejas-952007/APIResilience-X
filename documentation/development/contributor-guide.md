# M. Developer & Contributor Guide

## 1. Development Environment
```bash
# Rust checks (mandatory before every commit)
cargo fmt --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Operator Console (React + TypeScript)
cd web && npm install && npm run test:academy && npm run build

# Documentation Site (VitePress)
cd documentation && npm install && npm run docs:build
```

## 2. Extension Guides
- **Adding a Drift Detector:** Implement detection in `crates/arx-drift/src/` (`structural.rs`, `semantic.rs`, or `operational.rs`), emit a `DriftExplanation` with `DriftKind` (`crates/arx-core/src/models.rs`), and add adversarial tests in `crates/arx-drift/tests/algorithm_audit.rs`.
- **Adding a `TransformOp`:** Add variant to `TransformOp` in `crates/arx-core/src/models.rs`, enforce bounds in `crates/arx-adapter/src/validator.rs`, implement deterministic execution in `interpreter.rs`, and update `describeTransformOps` in `web/src/academy/recoveryWizard.ts`.
- **Adding an API Route:** Register handler in `crates/arx-cli/src/api.rs`, enforce input validation + audit logging, and add integration tests in `crates/arx-cli/tests/`.
- **Adding a Migration:** Append a forward-only `vN` function in `crates/arx-store/src/migrations.rs` without modifying historical V1–V8 definitions.

## 3. Workspace Lints
`Cargo.toml` enforces `unsafe_code = "forbid"`, `missing_docs = "warn"`, and Clippy `-D warnings`.
