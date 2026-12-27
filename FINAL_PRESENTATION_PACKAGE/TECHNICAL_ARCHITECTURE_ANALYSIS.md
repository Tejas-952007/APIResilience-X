# Technical Architecture Analysis — APIResilience-X

## 1. Six-Crate Modular Monolith (Acyclic DAG)
All code compiles into a single native Rust ELF binary (`arx`) with `unsafe_code = "forbid"` in `Cargo.toml`:

```text
                ┌───────────────────────────┐
                │          arx-cli          │
                │  CLI · Axum · Sim · TUI   │
                └─────┬───────┬──────┬──────┘
         ┌────────────┘       │      └────────────┐
         ▼                    ▼                   ▼
   ┌───────────┐        ┌───────────┐       ┌───────────┐
   │ arx-probe │        │ arx-drift │       │arx-adapter│
   └─────┬─────┘        └─────┬─────┘       └─────┬─────┘
         │                    │                   │
         └──────────────┬─────┴───────────────────┘
                        ▼
                  ┌───────────┐       ┌───────────┐
                  │ arx-store │──────▶│  arx-core │
                  └───────────┘       └───────────┘
```

- **Strict Boundary Rule:** `arx-probe`, `arx-drift`, `arx-adapter`, and `arx-store` never depend on one another; all shared DTOs and port traits live in `arx-core` (`CRATE_BOUNDARIES.md`).

---

## 2. Core Data & Control Flow
1. **Probe (`arx-probe`):** `BoundedHttpClient` validates DNS/IP against SSRF denylists, enforces timeouts & streaming byte limits, parses JSON up to depth `64`, redacts secrets, and writes an `ObservationRecord`.
2. **Fingerprint & Diff (`arx-drift`):** `FingerprintBuilder` folds arrays (`[*]`) and computes field types, quantiles, MAD, and Shannon entropy. `BehaviouralDriftEngine` compares recent observations against the saved baseline and produces `ExplainableDriftReport`.
3. **Impact (`arx-drift`):** `ImpactAnalysisEngine` traverses the persistent dependency graph (`dependency_nodes`, `dependency_edges`), matches drifted pointers using segment-aware RFC 6901 logic, verifies active adapter SHA-256 + endpoint isolation, and persists an immutable `ImpactRunSnapshot`.
4. **Adapter Recovery (`arx-adapter`):** `AdapterSynthesizer` proposes lossless `TransformOp` rules (`RenameField`, etc.) only when evidence proves semantic equivalence, sealing `transform_ops` with `artifact_sha256`. `RestrictedTransformInterpreter` executes pure-data ops only after validation, regression against Consumer JSON Schema, and explicit human approval.
5. **Audit (`arx-store`):** Mutations write an `audit_outbox` row inside the SQLite WAL transaction (`V1–V8`), then `JsonlAuditSink` acquires `AuditFileLock` and appends idempotently (`_outbox_id`) to `audit/arx-audit.jsonl` with SHA-256 hash chaining.

---

## 3. Security & Fail-Closed Guarantees
- **Zero `eval` / Zero Arbitrary Code Execution:** Adapters are pure-data `TransformOp` ASTs, never generated Rust/JS scripts.
- **Fail-Closed Safety Gates:** Missing required fields (`required_field_removed`), financial scale shifts (`semantic_meaning_changed`), type coercions (`data_type_changed`), and outages (`429`/`503`) are **never** silently masked by fabricated defaults.
- **Stale-Payload Prevention:** Frontend `AdaptersView` inspects `observations[0]` directly and refuses to run recovery against stale cached JSON if the latest observation failed.
