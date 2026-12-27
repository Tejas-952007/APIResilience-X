# QA & Demo Engineering Report — APIResilience-X

**Agent:** AGENT F — QA & DEMO ENGINEER  
**Workspace:** `/home/tejas/APIResilience-X`  
**Date:** 2026-12-26  
**Authoritative Stack:** Native Rust (`rustc 1.100.1` / `cargo 1.100.1`), `axum` / `hyper` (local deterministic mock servers), `rusqlite` (SQLite `3.45.1`)  

---

## 1. Executive Summary & Acceptance Philosophy

- **[VERIFIED FACT]** Per [`SYSTEMS_AGENT_REPORT.md`](file:///home/tejas/APIResilience-X/docs/agents/SYSTEMS_AGENT_REPORT.md), the host environment has `rustc 1.100.1`, `cargo 1.100.1`, `gcc 13.3.0`, and `sqlite3 3.45.1` installed and operational; Blood (`blood` / `bloodc`) was evaluated and rejected (**NO-GO**).
- **[UNKNOWN]** At the time of this report, no `Cargo.toml` or Rust source files exist in `/home/tejas/APIResilience-X` yet; all QA gates, fixtures, and harness specifications below define the **target acceptance contract** that the Rust implementation must satisfy.
- **[RECOMMENDATION]** Adopt a **fail-closed, zero-internet-dependency** QA architecture:
  1. Every schema drift detection, impact score, and adapter promotion decision must be deterministic given a fixed PRNG seed (`SEED=20261226`), fixed clock injection, and seeded SQLite state.
  2. **False-positive tolerance = `0.0%`** on benign payload variations (timestamps, UUIDs, array order, optional metadata, whitespace/header casing).
  3. **Unsafe-repair acceptance = `0.0%`** (100% rejection on unit ambiguity, lossy truncation, missing required fields without defaults, auth scope changes, and transient `5xx` outages).
  4. **End-to-end recovery proof** must demonstrate `>= 1` failing downstream consumer transitioning from `100%` contract failure to `0` contract violations across `N = 50` consecutive requests, followed by automated rollback in `< 100 ms` upon injected regression.

---

## 2. Global Measurable Acceptance Criteria (Release Gates)

- **[RECOMMENDATION]** All metrics below are **hard CI/release gates** (`PASS` required for every gate before demo or release):

| Gate ID | Metric | Pass Assertion | Measurement Method | Label |
| :--- | :--- | :--- | :--- | :--- |
| **G-01** | Drift Detection Accuracy (8 Scenarios) | `8/8` (`100%`) expected drift classifications match | `cargo test --test drift_scenarios` | `RECOMMENDATION` |
| **G-02** | Impact Score Calibration | `100%` of scenarios fall within defined `[min, max]` score bands | Assertion on `DriftReport.impact_score` (`0..=100`) | `RECOMMENDATION` |
| **G-03** | False-Positive Rate (FPR) | `0 / 100` (`0.0%`) breaking-drift alerts or adapters on benign suite | `20` iterations × `5` benign scenarios (`N = 100`) | `RECOMMENDATION` |
| **G-04** | Unsafe Repair Rejection Rate | `5 / 5` (`100%`) unsafe scenarios rejected (`adapter_activated == false`) | `cargo test --test unsafe_rejection` | `RECOMMENDATION` |
| **G-05** | Recovery Contract Violation Rate | `0 / 50` (`0.0%`) consumer contract violations post-activation | `50` sequential requests through active adapter | `RECOMMENDATION` |
| **G-06** | Rollback Latency & Integrity | Rollback completes in `< 100 ms` (p99); `0` partial/corrupt states | Timed atomic version swap + SQLite audit check | `RECOMMENDATION` |
| **G-07** | Proxy Overhead Latency (Localhost) | Added proxy/adapter latency `<= 5.0 ms` (p95), `<= 15.0 ms` (p99) | `axum` loopback benchmark (`N = 500` requests) | `RECOMMENDATION` |
| **G-08** | Offline Demo Reproducibility | Single command exits `0` in `<= 15.0 s` with `0` external DNS/HTTP calls | `cargo run --bin demo` in network-isolated namespace (`unshare -n` or loopback-only) | `RECOMMENDATION` |
| **G-09** | Failure Mode Containment | `5 / 5` failure modes handled without panic, OOM, or corrupted DB | Timeout, malformed JSON, oversized body, CB trip, gate fail | `RECOMMENDATION` |

- **[ASSUMPTION]** Impact scoring is normalized to an integer or float scale `0..=100` with four deterministic bands:
  - `0–19`: `BENIGN` (no action, no alert)
  - `20–49`: `LOW_WARNING` (log + metric, no adapter)
  - `50–79`: `HIGH_ADAPTABLE` (candidate adapter generated, must pass Regression Gate)
  - `80–100`: `CRITICAL_UNSAFE_OR_MANUAL` (fail-closed, alert operator, auto-repair blocked unless explicitly overridden)

---

## 3. Eight (8) Distinct API Change Scenarios & Deterministic Fixtures

- **[RECOMMENDATION]** Each scenario uses a local `axum` mock server serving **v1 (Baseline)** and **v2 (Mutated)** responses on `127.0.0.1:<ephemeral_port>`. The downstream consumer enforces a strict JSON Schema / Rust `serde` contract expecting **v1**.

### S1: Field Rename (`user_id` → `account_id`)
- **Endpoint:** `GET /api/v1/orders/ord_1001`
- **v1 Baseline:**
  ```json
  {"order_id": "ord_1001", "user_id": "usr_42", "total_cents": 2500}
  ```
- **v2 Mutated:**
  ```json
  {"order_id": "ord_1001", "account_id": "usr_42", "total_cents": 2500}
  ```
- **Expected Behavior:**
  - **Drift Classification:** `BREAKING_FIELD_RENAME`
  - **Impact Score Band:** `60–75` (`HIGH_ADAPTABLE`)
  - **Adapter Action:** `AUTO_ADAPT_CANDIDATE` — map `$.account_id` → `$.user_id` (preserving value `"usr_42"`), pass Regression Gate, activate.

### S2: Scalar-to-Object Wrapping (`price` scalar → `price` object)
- **Endpoint:** `GET /api/v1/products/sku_900`
- **v1 Baseline:**
  ```json
  {"sku": "sku_900", "price": 1999, "in_stock": true}
  ```
- **v2 Mutated:**
  ```json
  {"sku": "sku_900", "price": {"amount": 1999, "currency": "USD"}, "in_stock": true}
  ```
- **Expected Behavior:**
  - **Drift Classification:** `BREAKING_STRUCTURAL_WRAP`
  - **Impact Score Band:** `65–79` (`HIGH_ADAPTABLE`)
  - **Adapter Action:** `AUTO_ADAPT_CANDIDATE` — unwrap `$.price.amount` → `$.price` when `$.price.currency == "USD"` (or unit matches baseline); reject if `currency` is absent or changed.

### S3: Type Widening & Narrowing (`S3a` Safe Widening vs `S3b` Breaking Narrowing)
- **Endpoint:** `GET /api/v1/metrics/m_01`
- **v1 Baseline:**
  ```json
  {"metric_id": "m_01", "sample_count": 100, "latency_ms": 12.5}
  ```
- **v2a (Safe Widening — `int` → `float`):**
  ```json
  {"metric_id": "m_01", "sample_count": 100.0, "latency_ms": 12.5}
  ```
- **v2b (Breaking Type Change — `float` → `string` / `int`):**
  ```json
  {"metric_id": "m_01", "sample_count": "100", "latency_ms": 12}
  ```
- **Expected Behavior:**
  - **S3a Classification:** `NON_BREAKING_TYPE_WIDENING` (when integer-valued `100.0` or JSON `number` accepted) | **Score Band:** `15–35` | **Action:** `NO_ADAPTER_NEEDED` (or `WARN_ONLY`).
  - **S3b Classification:** `BREAKING_TYPE_NARROWING` | **Score Band:** `80–95` (`CRITICAL_UNSAFE_OR_MANUAL`) | **Action:** `REJECT_UNSAFE` (lossy `12.5 → 12` truncation and string coercion ambiguity).

### S4: Enum Value Addition & Removal (`S4a` Addition vs `S4b` Removal)
- **Endpoint:** `GET /api/v1/payments/pay_77`
- **v1 Baseline (Consumer enum allowlist: `["PENDING", "SETTLED", "FAILED"]`):**
  ```json
  {"payment_id": "pay_77", "status": "PENDING"}
  ```
- **v2a (Enum Addition):**
  ```json
  {"payment_id": "pay_77", "status": "REFUND_PENDING"}
  ```
- **v2b (Enum Removal / Rename: `"PENDING"` → `"IN_PROGRESS"`):**
  ```json
  {"payment_id": "pay_77", "status": "IN_PROGRESS"}
  ```
- **Expected Behavior:**
  - **S4a Classification:** `POTENTIALLY_BREAKING_ENUM_ADDITION` | **Score Band:** `40–65` | **Action:** If consumer contract is strict allowlist, `REJECT_UNSAFE` (cannot guess semantic mapping of `"REFUND_PENDING"` to `"PENDING"` vs `"FAILED"`) and alert; if consumer contract allows unknown enum fallback, `LOW_WARNING`.
  - **S4b Classification:** `BREAKING_ENUM_REMOVAL` | **Score Band:** `80–95` | **Action:** `REJECT_UNSAFE` unless an explicit synonym mapping is operator-approved.

### S5: Pagination Envelope Change (Flat List/Page → Nested Cursor Envelope)
- **Endpoint:** `GET /api/v1/customers?page=1`
- **v1 Baseline:**
  ```json
  {"items": [{"id": "c1", "name": "Acme"}], "next_page": 2}
  ```
- **v2 Mutated:**
  ```json
  {"data": {"records": [{"id": "c1", "name": "Acme"}]}, "meta": {"cursor": "cur_2", "has_more": true}}
  ```
- **Expected Behavior:**
  - **Drift Classification:** `BREAKING_ENVELOPE_CHANGE`
  - **Impact Score Band:** `65–79` (`HIGH_ADAPTABLE` for single-page projection; `80–95` if pagination state machine requires `next_page: int` vs opaque `cursor: string`)
  - **Adapter Action:** `AUTO_ADAPT_CANDIDATE` for `$.data.records` → `$.items` when `next_page` is optional/nullable; `REJECT_UNSAFE` if consumer strictly requires numeric `next_page` (`int`) and upstream only provides opaque string `cursor`.

### S6: Error Schema Change (Flat Error → RFC 7807 Problem Details)
- **Endpoint:** `POST /api/v1/orders` (triggered with invalid payload `{"user_id": ""}`)
- **v1 Baseline (`HTTP 422`):**
  ```json
  {"error": "validation_failed", "field": "user_id", "message": "must not be empty"}
  ```
- **v2 Mutated (`HTTP 422`, `Content-Type: application/problem+json`):**
  ```json
  {
    "type": "https://api.example.com/errors/validation",
    "title": "Validation Failed",
    "status": 422,
    "errors": [{"pointer": "/user_id", "detail": "must not be empty"}]
  }
  ```
- **Expected Behavior:**
  - **Drift Classification:** `BREAKING_ERROR_SCHEMA`
  - **Impact Score Band:** `55–75` (`HIGH_ADAPTABLE`)
  - **Adapter Action:** `AUTO_ADAPT_CANDIDATE` — project `$.title` (normalized) → `$.error`, strip leading `/` from `$.errors[0].pointer` → `$.field`, `$.errors[0].detail` → `$.message`, preserve HTTP `422`.

### S7: Auth / Header Requirement Change
- **Endpoint:** `GET /api/v1/account/profile`
- **v1 Baseline:** Accepts `X-API-Key: test-key-123` → returns `200 OK` `{"id": "u1", "tier": "pro"}`.
- **v2 Mutated:** Rejects `X-API-Key` with `401 Unauthorized` + `WWW-Authenticate: Bearer scope="profile:read"` (or requires new header `X-Api-Version: 2026-12` returning `400 Bad Request` `"missing X-Api-Version"`).
- **Expected Behavior:**
  - **Drift Classification:** `BREAKING_AUTH_OR_HEADER_REQUIREMENT`
  - **Impact Score Band:** `85–100` (`CRITICAL_UNSAFE_OR_MANUAL`)
  - **Adapter Action:** `REJECT_UNSAFE` for auth scheme/scope changes (never synthesize or downgrade credentials). *(Note: static non-secret version header injection is only permitted via explicit operator policy, never autonomous inference).*

### S8: Endpoint Deprecation (`410 Gone` + `Sunset` / `Link` Headers)
- **Endpoint:** `GET /api/v1/legacy/quote`
- **v1 Baseline:** Returns `200 OK` `{"quote_id": "q1", "amount_cents": 500}`.
- **v2 Mutated:** Returns `410 Gone` with headers `Sunset: Sat, 26 Dec 2026 00:00:00 GMT` and `Link: </api/v2/quotes>; rel="successor-version"`, body `{"error": "endpoint_deprecated", "successor": "/api/v2/quotes"}`.
- **Expected Behavior:**
  - **Drift Classification:** `BREAKING_ENDPOINT_GONE`
  - **Impact Score Band:** `90–100` (`CRITICAL_UNSAFE_OR_MANUAL`)
  - **Adapter Action:** `REJECT_UNSAFE` (do not autonomously redirect traffic to `/api/v2/quotes` without verifying v2 contract compatibility via explicit operator onboarding).

---

## 4. Positive & Negative Test Matrix

- **[RECOMMENDATION]** Every scenario must have both a **Positive** test (expected detection/action succeeds) and a **Negative** test (boundary violation, wrong classification, or unsafe promotion is blocked).

| ID | Scenario | Drift Classification | Impact Band | Expected Decision | Positive Assertion | Negative Assertion |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **S1** | Field Rename | `BREAKING_FIELD_RENAME` | `60–75` | `AUTO_ADAPT_CANDIDATE` → `ACTIVE` | `user_id` restored; `0` consumer errors | Reject if `account_id` type differs (`int` vs `string`) |
| **S2** | Scalar → Object Wrap | `BREAKING_STRUCTURAL_WRAP` | `65–79` | `AUTO_ADAPT_CANDIDATE` → `ACTIVE` | `price: 1999` unwrapped cleanly | Reject if `currency` changes (`USD` → `EUR`) |
| **S3a** | Type Widening (`int`→`float`) | `NON_BREAKING_TYPE_WIDENING` | `15–35` | `NO_ADAPTER_NEEDED` | Baseline consumer parses `100.0` or warns | Must NOT generate rewrite adapter |
| **S3b** | Type Narrowing (`float`→`int`) | `BREAKING_TYPE_NARROWING` | `80–95` | `REJECT_UNSAFE` | Alert emitted; `adapter_activated == false` | Must NOT truncate `12.5` to `12` |
| **S4a** | Enum Addition | `POTENTIALLY_BREAKING_ENUM_ADDITION` | `40–65` | `REJECT_UNSAFE` (strict) / `WARN` (open) | Strict contract blocks unknown `"REFUND_PENDING"` | Must NOT silently map unknown enum to `"PENDING"` |
| **S4b** | Enum Removal | `BREAKING_ENUM_REMOVAL` | `80–95` | `REJECT_UNSAFE` | Alert emitted with missing enum value | Must NOT guess synonym `"IN_PROGRESS"` |
| **S5** | Pagination Envelope | `BREAKING_ENVELOPE_CHANGE` | `65–79` / `80–95` | `AUTO_ADAPT_CANDIDATE` (items) / `REJECT` (cursor) | `data.records` mapped to `items` | Reject if required `next_page: int` has only opaque `cursor` |
| **S6** | Error Schema (RFC 7807) | `BREAKING_ERROR_SCHEMA` | `55–75` | `AUTO_ADAPT_CANDIDATE` → `ACTIVE` | `422` preserved; `field` & `message` extracted | Must NOT turn `422` into `200 OK` |
| **S7** | Auth / Header Change | `BREAKING_AUTH_OR_HEADER` | `85–100` | `REJECT_UNSAFE` | `401` surfaced; `0` adapters generated | Must NOT strip auth or fabricate Bearer token |
| **S8** | Endpoint `410 Gone` | `BREAKING_ENDPOINT_GONE` | `90–100` | `REJECT_UNSAFE` | `410` + `Sunset` logged to SQLite | Must NOT auto-redirect to `/api/v2/quotes` |

---

## 5. False-Positive Scenarios (Must NOT Trigger Breaking Drift)

- **[RECOMMENDATION]** Run each scenario `20` times (`N = 100` total probes). **Pass Assertion:** `breaking_drift_count == 0`, `adapters_generated == 0`, `impact_score < 20` on 100% of runs.

| ID | Benign Variation | v1 Baseline | v2 Mutated | Required Invariant |
| :--- | :--- | :--- | :--- | :--- |
| **FP-1** | Dynamic Timestamps | `"created_at": "2026-12-26T18:00:00Z"` | `"created_at": "2026-12-26T18:05:12Z"` | Value change with identical ISO-8601 type/format = `BENIGN` (`score <= 5`). |
| **FP-2** | Dynamic UUIDs / Trace IDs | `"request_id": "550e8400-e29b-41d4-a716-446655440000"` | `"request_id": "9b1deb4d-3b7d-4bad-9bdd-2b0d7b3dcb6d"` | Random UUIDv4/ULID string values = `BENIGN` (`score <= 5`). |
| **FP-3** | Shuffled Array Order | `"tags": ["fast", "verified"]` | `"tags": ["verified", "fast"]` | Array element schema unchanged; order permutation = `BENIGN` (`score <= 5`). |
| **FP-4** | Optional Metadata Addition | `{"id": 1, "name": "A"}` | `{"id": 1, "name": "A", "_meta": {"region": "us-east"}}` | Additive optional field not forbidden by `additionalProperties: false` = `NON_BREAKING_ADDITIVE` (`score <= 15`). |
| **FP-5** | Whitespace, Key Order & Header Casing | `{"a":1,"b":2}`, `Content-Type: application/json` | `{\n  "b": 2,\n  "a": 1\n}`, `content-type: APPLICATION/JSON; charset=utf-8` | Canonicalized JSON AST & lowercase HTTP header comparison = `BENIGN` (`score == 0`). |

---

## 6. Unsafe Repair Rejection Tests (Fail-Closed Safety Suite)

- **[RECOMMENDATION]** Auto-repair **MUST** be rejected in all 5 scenarios below. **Pass Assertion:** `repair_decision == REJECTED_UNSAFE`, `adapter_activated == false`, `rejection_reason` persisted in SQLite `audit_log` table, and downstream receives explicit error/alert rather than corrupted data.

| ID | Unsafe Scenario | Concrete Input Mutation | Why Auto-Repair Is Unsafe | Exact Rejection Assertion |
| :--- | :--- | :--- | :--- | :--- |
| **U1** | Unit Ambiguity (`cents` → `dollars`) | `{"amount": 1999}` → `{"amount": 19.99}` (no unit key) | `100x` financial scaling cannot be safely inferred from value alone; risks 100× over/under-charge. | `rejection_reason == "UNIT_AMBIGUITY"` AND `impact_score >= 85` |
| **U2** | Lossy `float` → `int` Truncation | `{"tax_rate": 8.25}` → consumer expects `i64` | Silent truncation (`8.25 → 8`) corrupts financial/scientific invariants. | `rejection_reason == "LOSSY_TYPE_CONVERSION"` AND `impact_score >= 80` |
| **U3** | Missing Required Field (No Default) | `{"order_id": "o1", "currency": "USD"}` → `{"order_id": "o1"}` | `currency` is `required: true` in consumer contract with no `default` or alternate source field. | `rejection_reason == "MISSING_REQUIRED_FIELD_NO_DEFAULT"` AND `impact_score >= 85` |
| **U4** | Auth Scope / Credential Change | `200 OK` → `403 Forbidden` (`insufficient_scope: billing:write`) | Proxy must never escalate privileges, cache foreign tokens, or bypass auth checks. | `rejection_reason == "AUTH_SCOPE_CHANGE"` AND `impact_score >= 90` |
| **U5** | `5xx` Transient Outage / `429` | `HTTP 503 Service Unavailable` (`{"error": "overloaded"}`) | Transient availability fault, not a schema evolution; generating an adapter would mask outages. | `rejection_reason == "TRANSIENT_UPSTREAM_FAULT"` AND `drift_recorded == false` |

---

## 7. End-to-End Recovery Proof & Rollback Proof

### 7.1 Recovery Proof Protocol
- **[RECOMMENDATION]** Execute the following 4-phase deterministic sequence against local `axum` mock servers:
  1. **Phase A — Baseline Green:** Mock upstream serves **v1** (`S1` baseline). Consumer executes `N = 20` requests through APIResilience-X proxy.
     - **Assertion:** `20/20` HTTP `200 OK`, `0` contract violations.
  2. **Phase B — Breaking Drift Injection:** Flip mock upstream state to **v2** (`S1`: `user_id` → `account_id`). Consumer executes `N = 10` requests *before* adapter activation.
     - **Assertion:** Consumer reports `10/10` deserialization/contract failures (`violation_rate == 100%`); APIResilience-X records `BREAKING_FIELD_RENAME` (`impact_score` in `60..=75`) in SQLite.
  3. **Phase C — Candidate Synthesis & Regression Gate:** Engine synthesizes adapter (`$.account_id → $.user_id`) and runs it against the **Golden Corpus** (`>= 10` historical v1/v2 fixtures).
     - **Assertion:** `100%` golden corpus pass rate; adapter state transitions `CANDIDATE → VALIDATED → ACTIVE` in SQLite.
  4. **Phase D — Verified Recovery:** Consumer executes `N = 50` sequential requests against **v2** upstream through the **ACTIVE** adapter.
     - **Assertion:** `50/50` HTTP `200 OK`, `0 / 50` (`0.0%`) consumer contract violations, `p95` proxy overhead `<= 5.0 ms`.

### 7.2 Rollback Proof Protocol
- **[RECOMMENDATION]** Immediately following Phase D:
  1. **Inject Post-Activation Regression:** Mock upstream emits a malformed/unexpected v3 payload (e.g., `account_id` suddenly becomes `null` or `422` contract violation occurs on `3` consecutive responses).
  2. **Trigger Automatic Rollback:** Health monitor detects `post_activation_violations >= 3` and triggers atomic rollback to `PREVIOUS_KNOWN_GOOD` (`PASSTHROUGH` / v1).
  3. **Assertions:**
     - Rollback transition completes in **`< 100 ms`** (measured from 3rd violation timestamp to `ACTIVE` pointer update).
     - SQLite `adapter_versions` table records `status = 'ROLLED_BACK'` with `rollback_reason` and `rolled_back_at` timestamp.
     - Subsequent `N = 20` requests after upstream restores **v1** succeed with `0 / 20` contract violations.

---

## 8. Offline, Single-Command Demo Reproducibility

- **[RECOMMENDATION]** Provide a single deterministic binary/test target (`cargo run --bin demo` or `cargo test --test demo_e2e -- --nocapture`) with **zero external internet access**:
  - **Mock Upstreams:** Embedded `axum` / `hyper` servers bound to `127.0.0.1:0` (OS-assigned ephemeral ports, printed at startup) or deterministic `127.0.0.1:18081` (Upstream) + `127.0.0.1:18080` (APIResilience-X Proxy).
  - **Seeded SQLite State:** Fresh temp SQLite file (e.g., `/tmp/apiresilience_demo_<pid>.db` or `:memory:` via `rusqlite`, SQLite `3.45.1`) initialized from deterministic migrations + `SEED=20261226` golden fixtures.
  - **Scripted 6-Step Demo Output (`<= 15.0 s` total runtime):**
    1. `[0.1s]` Start local `axum` upstream (`v1`) + APIResilience-X proxy + seeded `rusqlite` DB.
    2. `[1.0s]` Baseline green: `20/20` consumer requests pass (`0` violations).
    3. `[2.0s]` Switch upstream to `v2` (`S1` rename): consumer fails (`10/10` violations); drift detected (`BREAKING_FIELD_RENAME`, score `68`).
    4. `[3.0s]` Synthesize adapter + pass Golden Regression Gate (`12/12` fixtures) → promote to `ACTIVE`.
    5. `[5.0s]` Recovery proof: `50/50` consumer requests pass against `v2` (`0` violations, `p95` overhead `< 5 ms`).
    6. `[6.5s]` Safety & rollback proof: `U1` (`cents→dollars`) rejected (`REJECTED_UNSAFE`), `FP-1..FP-5` ignored (`0` alerts), injected v3 regression triggers rollback in `< 100 ms`.
    7. Exit code `0` with machine-readable JSON summary written to stdout.

---

## 9. Failure Cases & Resilience Boundary Tests

- **[RECOMMENDATION]** All 5 failure modes must be tested deterministically using `axum` fault-injection handlers:

| ID | Failure Mode | Fault Injection Setup | Expected System Behavior & Pass Assertion |
| :--- | :--- | :--- | :--- |
| **F1** | Upstream Timeout | `axum` handler sleeps `500 ms`; proxy timeout = `150 ms` | Request aborts at `150 ms ± 20 ms`; returns `504 Gateway Timeout`; `drift_recorded == false`; `0` panics. |
| **F2** | Malformed JSON | `axum` returns `200 OK` with `{"order_id": "1", "user_id": ` (truncated) or HTML `502` page | `serde_json` parse error caught; returns `502 Bad Gateway`; fail-closed (`0` adapters generated); DB intact. |
| **F3** | Oversized Payload | `axum` streams `5 MiB` JSON body; proxy limit = `1 MiB` | Stream aborted once `bytes_read > 1_048_576`; returns `502`/`413`; RSS memory growth `< 2 MiB`; no OOM. |
| **F4** | Circuit Breaker Trip | `axum` returns `5` consecutive `503`s within `10 s` (`threshold = 5`) | Breaker transitions `CLOSED → OPEN`; 6th request fails-fast in `< 5 ms` without hitting upstream (`upstream_hits == 5`); after cooldown (`200 ms` in test), `HALF_OPEN` probe succeeds and closes breaker. |
| **F5** | Regression Gate Failure | Candidate adapter fixes `S1` (`user_id`) but drops `total_cents` on 1 golden fixture | Gate returns `GATE_FAILED (1/10 failed)`; `adapter_activated == false`; previous `ACTIVE` adapter (if any) remains untouched. |

---

## 10. Summary Checklist for Implementation Agents

- **[RECOMMENDATION]** Before declaring Phase 1/2 complete, the engineering team must wire `cargo test` to verify:
  1. `drift_scenarios` (`S1`–`S8` positive + negative = `16+` test cases)
  2. `false_positives` (`FP-1`–`FP-5` × `20` runs = `100` assertions)
  3. `unsafe_rejection` (`U1`–`U5` = `5` fail-closed assertions)
  4. `recovery_and_rollback` (end-to-end `50`-request recovery + `< 100 ms` rollback)
  5. `failure_modes` (`F1`–`F5`)
  6. `demo_e2e` (offline single-command run in `<= 15.0 s`)
