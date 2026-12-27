# Phase 3 Implementation Plan — Behavioural Intelligence Engine

**Date:** 2026-12-26  
**Workspace:** `/home/tejas/APIResilience-X`  
**Authoritative Spec:** `docs/PROJECT_SPECIFICATION.md` & `docs/agents/ALGORITHM_AGENT_REPORT.md`

---

## 1. Crate & Module Layout

All intelligence algorithms live in `arx-drift` (zero circular dependencies, zero `unsafe` code, zero ML/AI dependencies):

- **`crates/arx-core`:**
  - Extend `BehaviourFingerprint` with `sample_count`, `latency_p99_ms`, `latency_mad_ms`, `volatile_headers`, `error_envelope`, and `shape_by_status: BTreeMap<u16, BTreeMap<String, FieldProfile>>`.
  - Add `FieldProfile`, `FormatTag`, `ErrorEnvelope`, `DriftDimension` (`Structural`, `Semantic`, `Operational`), `ExplainableDriftReport`, `DriftExplanation`, and `StateStore::save_fingerprint` / `latest_fingerprint` / `list_fingerprints`.
- **`crates/arx-store`:**
  - Add `V3` SQLite migration (`behaviour_fingerprints` table + `idx_fingerprints_endpoint_time`).
  - Implement `save_fingerprint` and `latest_fingerprint` in `SqliteStore`.
- **`crates/arx-drift`:**
  - `src/fingerprint.rs`: `FingerprintBuilder::from_observations(endpoint_id, &[ApiObservation]) -> ArxResult<BehaviourFingerprint>`
    - Deterministic `BTreeMap` traversal over RFC 6901 + `[*]` paths (capped at `D_max = 32`).
    - Nearest-rank latency quantiles ($p_{50}, p_{95}, p_{99}$) and `MAD`.
    - Normalized Shannon entropy ($H_{\text{norm}} \ge 0.90$) ephemeral-ID tagging (`is_ephemeral_id`).
    - Format inference (`Uuid`, `Iso8601Timestamp`, `Iso8601Date`, `Email`, `Uri`, `NumericString`, `Hex`, `FreeText`, `None`).
    - Enum sketches ($|U| \le 32$ and $|U|/n \le 0.25$ for $n \ge 20$, or $|U| \le 8$ for smaller samples).
    - Numeric range `{ min, max }` & pagination/error envelope detection.
  - `src/structural.rs`: Structural drift detector (field added/removed, binomial sparse-absence gate $P_{\text{chance}} = (1 - p_{\text{base}})^{N_{\text{cand}}} > 0.05$, normalized Jaro-Winkler + type-Jaccard rename matching $\text{sim} \ge 0.75$, envelope wrap/unwrap, nullability changes).
  - `src/semantic.rs`: Semantic drift detector (type widening/narrowing/incompatible, format changes, enum additions/removals, numeric scale/range shifts such as cents-to-dollars, default/constant value shifts, pagination pattern changes).
  - `src/operational.rs`: Operational drift detector (status code distribution shifts, new `4xx`/`5xx`/`429` error introductions, required header added/removed, content-type changes, MAD/$p_{95}$ latency envelope breaches).
  - `src/compatibility.rs`: `SemanticCompatibilityClassifier` implementing the 4-state worst-case lattice (`NON_BREAKING < SOFT_BREAKING < AMBIGUOUS < HARD_BREAKING`), weakest-link confidence $C_{\text{total}}$, and `BlastRadiusImpactScorer` (`0..=100` -> `ImpactTier`).
  - `src/report.rs`: `ExplainableDriftReport` builder producing structured per-event explanations (`rationale`, `dimension`, `evidence`, `confidence`, `classification`) + `DriftAnalyzer` implementation (`BehaviouralDriftEngine`).
- **`crates/arx-cli`:**
  - Add `arx fingerprint --endpoint-id <id> [--limit 50]` and `arx diff --endpoint-id <id> [--baseline-obs ...]` / `arx diff --observations ...` while preserving all Phase 1–2 commands.
  - Add E2E tests covering all 8 simulator scenarios **plus** previously unseen API shapes (nested objects, polymorphic arrays, unseen status codes, sparse optional fields, ephemeral noise suppression).
