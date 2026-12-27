# Operating Model, Goals & Supported Changes

## 1. Product Goals & Explicit Non-Goals

### Goals
- **Evidence-First Detection:** Learn expected API behaviour from real HTTP observations persisted in SQLite (`observations`, `behaviour_fingerprints`).
- **Explainable Diagnostics:** Every drift finding and impact score carries structured rationales, statistical evidence, and source pointers.
- **Deterministic & Reproducible:** Impact runs persist immutable `ImpactRunSnapshot` records with SHA-256 digests so historical audits reproduce identically even after the live dependency graph changes.
- **Tamper-Evident Governance:** Every mutation writes an atomic `audit_outbox` record in SQLite and flushes to a SHA-256 hash-chained `arx-audit.jsonl` log.

### Explicit Non-Goals
- **No Unbounded Code Generation:** APIResilience-X will never synthesize or `eval` arbitrary scripts.
- **No Silent Data Guessing:** Missing required fields (`MISSING_FIELD_NO_SAFE_DEFAULT`) or financial scale shifts are never patched with guessed defaults.
- **No Fabricated Dependencies:** Dependency graph edges require explicit registration or persisted evidence (`DependencyEvidenceKind`); unknown dependencies remain unknown.
- **No ML Black Boxes:** All drift detection uses deterministic statistical and structural algorithms (nearest-rank quantiles, MAD, Shannon entropy, binomial sparse-absence gate, Jaro-Winkler).

---

## 2. Supported Change Categories

| Category | Example | Engine Classification | Automatic Adapter? |
| --- | --- | --- | --- |
| Lossless Field Rename | `name` → `display_name` | `SoftBreaking` | Yes (with validation + regression + human approval) |
| Envelope Wrap / Unwrap | `[*]/id` → `/items[*]/id` | `SoftBreaking` | Reviewed / bounded |
| Benign Additive Field | New optional `nickname` | `NonBreaking` | Not needed |
| Ephemeral Identifier Noise | Changing UUIDs / timestamps | Filtered as noise | Not needed |
| Required Field Removed | `email` deleted | `HardBreaking` | **No — safely rejected** |
| Incompatible Type Change | `amount_cents` int → string | `HardBreaking` | **No — safely rejected** |
| Numeric Scale / Financial Shift | `2500` cents → `25.00` dollars | `HardBreaking` | **No — safely rejected** |
| Operational Outage / Rate Limit | `HTTP 429` / `HTTP 503` burst | `Operational` (`HardBreaking` / `SoftBreaking`) | **No — operational alert** |

---

## 3. End-to-End Operating Loop

```mermaid
flowchart LR
  A[Register Endpoint] --> B[Observe Healthy Baseline]
  B --> C[Save BehaviourFingerprint]
  C --> D[Map Dependency Graph]
  D --> E[Detect Structural/Semantic/Operational Drift]
  E --> F[Propagate Blast Radius]
  F --> G{Lossless & Safe?}
  G -- Yes --> H[Propose -> Validate -> Regress -> Approve -> Activate]
  G -- No --> I[Reject Unsafe Recovery & Alert Operator]
  H --> J[Verify Recovery & Audit Chain]
```

## 4. Source References
- Core domain models: `crates/arx-core/src/models.rs`
- Configuration & limits: `crates/arx-core/src/config.rs`
- Drift & compatibility engine: `crates/arx-drift/src/report.rs`, `crates/arx-drift/src/compatibility.rs`
