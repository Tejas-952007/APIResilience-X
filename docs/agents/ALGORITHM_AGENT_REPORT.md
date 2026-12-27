# APIResilience-X — Algorithm Engineering Specification

**Agent:** AGENT D — ALGORITHM ENGINEER  
**Date:** 2026-12-26  
**Workspace:** `/home/tejas/APIResilience-X`  
**Authoritative Tech Stack:** Native Rust (`rustc 1.100.1` / `cargo 1.100.1`), `serde_json` AST, `jsonschema`, SQLite (`rusqlite`), Deterministic Declarative Transform AST (with optional `wasmtime` sandbox)

> **Quality Control Legend:** Every major technical claim in this document is tagged with one of:  
> `VERIFIED FACT` | `TESTED RESULT` | `RECOMMENDATION` | `ASSUMPTION` | `UNKNOWN` | `BLOCKER`

---

## 0. Architectural & Mathematical Foundations

- **[VERIFIED FACT]** Per Phase 0 (`SYSTEMS_AGENT_REPORT.md`), the target host runs `rustc 1.100.1`, `cargo 1.100.1`, and `sqlite3 3.45.1` on Linux `x86_64`, and Blood was rejected (`NO-GO`) due to unaudited TLS and missing local toolchains.
- **[RECOMMENDATION]** All six core algorithms must execute **deterministically** in native Rust using `BTreeMap` / `BTreeSet` (never `HashMap` iteration order) and canonical JSON serialization so that identical inputs yield bit-identical fingerprints, drift reports, and adapter ASTs.
- **[RECOMMENDATION]** Do **not** place non-deterministic LLM calls inside the change-detection, compatibility-gating, or adapter-execution hot paths. If LLM assistance is ever used offline for human-reviewed suggestions, every generated transform must still pass Algorithms 5 and 6 unchanged.

### Shared Canonical Path Notation
All JSON structural algorithms operate on `serde_json::Value` ASTs indexed by **Canonical Generalized JSON Pointers** (RFC 6901 extended with array element wildcard `[*]`):
- Root object field `user_id` $\rightarrow$ `"/user_id"`
- Elements of array `items` $\rightarrow$ `"/items[*]"`
- Field `price` inside array `items` $\rightarrow$ `"/items[*]/price"`
- Escaping: `~` $\rightarrow$ `~0`, `/` $\rightarrow$ `~1` (RFC 6901).

---

## 1. Behaviour Fingerprinting (`Algorithm 1: EndpointBehaviourFingerprint`)

### 1.1 Inputs
- `endpoint_id`: `(method: HttpMethod, route_template: String)` (e.g., `(GET, "/v1/orders/{id}")`).
- `samples`: `Vec<ProbeObservation>` where $N = |\text{samples}| \ge 1$ (recommended $N \ge 20$ for stable enum/nullability inference; $N \ge 30$ for $p_{99}$ latency envelopes). Each `ProbeObservation` contains:
  - `status_code: u16`
  - `headers: Vec<(String, String)>` (header names lowercased, values trimmed)
  - `latency_ms: { connect_ms: f64, ttfb_ms: f64, total_ms: f64 }`
  - `body_bytes: &[u8]`
  - `request_context: { auth_scheme: Option<String>, query_keys: BTreeSet<String> }`

### 1.2 Outputs
An `EndpointFingerprint` struct (persisted in SQLite via `rusqlite` as canonical JSON + indexed hash columns):
1. **`status_distribution`**: `BTreeMap<u16, f64>` (empirical PMF $P(s) = \frac{\text{count}(s)}{N}$) and `status_class_counts` (`2xx`, `3xx`, `4xx`, `5xx`).
2. **`header_signature`** (per status class):
   - `required_headers`: headers present in $\ge 95\%$ of observations.
   - `volatile_headers`: headers excluded from value-equality checks (allowlist: `date`, `x-request-id`, `x-trace-id`, `traceparent`, `etag`, `cf-ray`, `age`, `expires`, `x-ratelimit-remaining`, plus any header with normalized entropy $H_{\text{norm}} \ge 0.90$).
   - `content_type_set`: `BTreeSet<String>` (media type without volatile boundary parameters).
   - `auth_challenge_schemes`: `BTreeSet<String>` extracted from `www-authenticate` on `401`/`403`.
3. **`latency_envelope`** (per status class, using `total_ms` and `ttfb_ms`):
   - Deterministic nearest-rank quantiles: $p_{50}, p_{95}, p_{99}$ at index $\lceil q \cdot N \rceil - 1$ on sorted observations.
   - Robust dispersion: $\text{MAD} = \text{median}(|x_i - p_{50}|)$ and $\text{IQR} = p_{75} - p_{25}$.
4. **`structural_shape_by_status`**: `BTreeMap<u16, ShapeTrie>` mapping each canonical path $p$ to a `FieldProfile`:
   - `type_mask`: 7-bit mask over `{Null, Bool, Int, Float, String, Array, Object}`.
   - `presence_ratio`: $\frac{\text{count}(p \text{ present})}{\text{parent\_instance\_count}} \in (0, 1]$.
   - `null_ratio`: $\frac{\text{count}(p = \text{null})}{\text{count}(p \text{ present})} \in [0, 1]$.
   - `format_tag`: `{Uuid, Iso8601Timestamp, Iso8601Date, Email, Uri, NumericString, Hex, FreeText, None}` via deterministic regex/parser cascade.
   - `is_ephemeral_id`: `bool` (true if high-entropy identifier; see §1.3).
   - `enum_sketch`: `Option<BTreeSet<CanonicalScalar>>` (populated only if unique count $|U| \le K_{\text{enum}} = 32$ and $\frac{|U|}{n_{\text{non\_null}}} \le 0.25$ when $n_{\text{non\_null}} \ge 20$).
   - `numeric_range`: `Option<{ min: f64, max: f64 }>`.
   - `array_len_stats`: `Option<{ min: usize, max: usize, p50: usize }>`.
   - `shape_hash`: `BLAKE3` / `SHA-256` over sorted `(path, type_mask, nullable_flag)` tuples.
5. **`pagination_envelope`**: `PaginationPattern` $\in \{\text{Cursor}, \text{OffsetLimit}, \text{LinkHeader}, \text{None}\}$.
6. **`error_envelope`**: `Option<{ code_path: Option<String>, message_path: Option<String>, details_path: Option<String> }>` inferred from `4xx`/`5xx` bodies.

### 1.3 Formulas & Heuristics
- **[RECOMMENDATION] Normalized Shannon Entropy for Ephemeral Field Detection:**
  For non-null scalar values at path $p$ with $n = \text{count}(p \ne \text{null}) \ge 5$:
  $$H_{\text{norm}}(p) = \frac{-\sum_{v \in U} \frac{c_v}{n} \log_2 \frac{c_v}{n}}{\log_2(n)}$$
  Tag `is_ephemeral_id = true` iff $H_{\text{norm}}(p) \ge 0.90$ **AND** (`format_tag` $\in \{\text{Uuid}, \text{Iso8601Timestamp}, \text{Hex}\}$ OR key name matches `/(id|uuid|guid|trace|request_id|timestamp|created_at|updated_at|nonce)$/i`).
- **[RECOMMENDATION] Array Element Folding:** All elements of an array at path $P$ are folded into $P[*]$. If $P$ has $M$ total elements across $K$ non-empty array instances, child field $P[*]/x$ has `presence_ratio` $= \frac{\text{count}(x \text{ in element})}{M}$.
- **[RECOMMENDATION] Pagination Detection:**
  - `Cursor`: response has an array at `items_path` (size $\ge 0$) **and** a sibling string/null scalar matching `/(next_?cursor|next_?page_?token|after|continuation)/i`.
  - `OffsetLimit`: sibling integer fields matching `/(total|total_?count|count)/i` and `/(limit|page_?size|per_page|offset|page)/i`.
  - `LinkHeader`: `link` header contains `rel="next"` or `rel="prev"`.

### 1.4 Edge Cases
- **`204 No Content` / `304 Not Modified` / empty body:** Recorded as `ShapeTrie::Empty` (valid, not a parse error).
- **Non-JSON bodies (HTML gateway errors, plain text):** Stored as `BodyKind::Text { len_bucket, prefix_hash }` without failing fingerprinting.
- **Deeply nested JSON ($D > 32$) or huge arrays ($L > 200$):** Depth capped at $D_{\max} = 32$ with `DepthTruncated` marker; arrays with $L > 200$ use deterministic stride sampling ($\text{step} = \lfloor L / 200 \rfloor$) to bound CPU.
- **Heterogeneous / Polymorphic arrays:** `type_mask` captures the union of types; if objects in $P[*]$ share a low-cardinality discriminator key (`type`, `kind`, `@type`), sub-profiles are also keyed by `(P[*], discriminator_value)`.

### 1.5 Complexity
- **Time:** $O(N \cdot S_{\text{avg}} \cdot \log P + N \log N)$ where $N$ = sample count, $S_{\text{avg}}$ = average JSON AST nodes per response, $P$ = unique canonical paths.
- **Space:** $O(P \cdot K_{\text{enum}} + N)$ per endpoint.

### 1.6 Failure Modes
- **Cold-start under-sampling ($N < 5$):** `presence_ratio` and `enum_sketch` are statistically unstable. Mitigated by tagging fingerprint `sample_sufficiency` $\in \{\text{INSUFFICIENT } (N < 5),\ \text{LOW } (5 \le N < 20),\ \text{ADEQUATE } (N \ge 20)\}$.
- **Unobserved conditional branches:** A rare error or optional sub-object never triggered during baseline probing will be absent from the baseline `ShapeTrie` (`ASSUMPTION`: baseline probes cover primary success and expected error paths).

---

## 2. Multi-Dimensional Change Detection (`Algorithm 2: MultiDimensionalDriftDetector`)

### 2.1 Inputs
- `baseline: &EndpointFingerprint`
- `candidate: &EndpointFingerprint`
- `noise_policy: &NoiseFilterConfig` (volatile header list, latency thresholds, minimum sample floor)

### 2.2 Outputs
A `DriftReport` containing:
- `events: Vec<DriftEvent>` partitioned across 6 dimensions:
  1. **Structural:** `FieldAdded`, `FieldRemoved`, `FieldAmbiguousAbsence`, `FieldRenamedCandidate(from, to, sim, margin)`, `NullabilityWidened`, `NullabilityTightened`, `EnvelopeWrapped` / `EnvelopeUnwrapped`.
  2. **Type:** `TypeWidened` (e.g., `Int -> Float`), `TypeNarrowed`, `TypeIncompatible` (e.g., `Bool -> Object`, `Int -> Bool`), `FormatChanged` (e.g., `Iso8601Timestamp -> Int`).
  3. **Semantic / Value-Range:** `EnumValuesAdded`, `EnumValuesRemoved`, `NumericRangeShifted` (sign flip or order-of-magnitude scale shift, e.g. cents $[100, 9900] \to$ dollars $[1.0, 99.0]$).
  4. **Header / Auth:** `AuthSchemeChanged`, `RequiredHeaderRemoved`, `RequiredHeaderAdded`, `ContentTypeChanged`.
  5. **Status Code:** `SuccessCodeChanged` (e.g., `200 -> 201`), `NewErrorCodeIntroduced`, `ErrorRateSpike`.
  6. **Behavioural / Latency:** `LatencyEnvelopeBreach`.
- `filtered_noise_count: usize`
- `drift_magnitude: f64` $\in [0.0, 1.0]$

### 2.3 Formulas & Heuristics
- **[RECOMMENDATION] Noise Filtering Rules (Applied Prior to Diff Emission):**
  1. Ignore value/enum/numeric-range diffs on any field where `baseline.is_ephemeral_id == true` (still check *presence* and *type_mask*).
  2. Ignore `volatile_headers` (`date`, `x-request-id`, `etag`, etc.).
  3. Ignore array element ordering by comparing folded `P[*]` profiles rather than `[0]`, `[1]`.
- **[RECOMMENDATION] Binomial Sparse-Absence Gate (Prevents False-Positive `FieldRemoved`):**
  If field $p$ had baseline presence ratio $p_{\text{base}} < 1.0$ and is absent in $N_{\text{cand}}$ candidate samples, compute the probability of observing zero occurrences by chance:
  $$P_{\text{chance}}(0 \mid p_{\text{base}}, N_{\text{cand}}) = (1 - p_{\text{base}})^{N_{\text{cand}}}$$
  - If $P_{\text{chance}} > 0.05$, emit `FieldAmbiguousAbsence` instead of `FieldRemoved`.
  - If $P_{\text{chance}} \le 0.05$ (or $p_{\text{base}} = 1.0$ and $N_{\text{cand}} \ge 3$), emit `FieldRemoved`.
- **[RECOMMENDATION] Deterministic Field Rename Matching:**
  Let $R$ be removed paths and $A$ be added paths. For each pair $(r, a) \in R \times A$ within depth difference $|\text{depth}(r) - \text{depth}(a)| \le 1$:
  $$\text{sim}(r, a) = 0.45 \cdot \text{JW}_{\text{norm}}(\text{leaf}(r), \text{leaf}(a)) + 0.30 \cdot J(\text{types}(r), \text{types}(a)) + 0.15 \cdot \mathbb{I}[\text{fmt}(r) = \text{fmt}(a)] + 0.10 \cdot \text{prefix\_sim}(r, a)$$
  where $\text{JW}_{\text{norm}}$ is Jaro-Winkler similarity after stripping `_`/`-` and lowercasing (so `userId` vs `user_id` scores `1.0`), and $J$ is Jaccard similarity on `type_mask`.
  - Compute greedy/Hungarian bipartite assignment. Emit `FieldRenamedCandidate(r, a, sim, margin)` if $\text{sim}(r, a) \ge 0.75$, where `margin` $= \text{sim}(r, a) - \max_{a' \ne a} \text{sim}(r, a')$.
- **[RECOMMENDATION] Envelope Wrap/Unwrap Detection:**
  If baseline root is `Array` (`/[*]`) and candidate root is `Object` containing a single array field `/k[*]` whose child `ShapeTrie` matches baseline `/[*]` with Jaccard path overlap $\ge 0.80$, emit `EnvelopeWrapped { wrapper_key: k }` (and symmetric `EnvelopeUnwrapped`).
- **[RECOMMENDATION] Robust Latency Drift Formula:**
  Let $\Delta_{50} = \text{cand}.p_{50} - \text{base}.p_{50}$, $r_{95} = \frac{\text{cand}.p_{95}}{\max(\text{base}.p_{95}, 1.0)}$, and $\sigma_{\text{MAD}} = \max(1.4826 \cdot \text{base}.\text{MAD},\ 5.0\text{ ms})$.
  Emit `LatencyEnvelopeBreach` iff:
  $$\left(r_{95} > 2.0 \ \land\ (\text{cand}.p_{95} - \text{base}.p_{95}) > 50.0\text{ ms}\right) \ \lor\ \frac{\Delta_{50}}{\sigma_{\text{MAD}}} > 4.0$$

### 2.4 Edge Cases
- **CamelCase $\leftrightarrow$ snake_case renames:** Handled by token-normalized Jaro-Winkler ($\text{JW}_{\text{norm}} = 1.0$).
- **Two similar fields removed simultaneously** (e.g., `billing_id` and `shipping_id` both renamed): `margin` drops near `0.0`, preventing false confident pairing.
- **Scale shifts without type change** (e.g., `price` changes from integer cents to float dollars): caught by `TypeWidened(Int -> Float)` + `NumericRangeShifted`.

### 2.5 Complexity
- **Time:** $O(P_{\text{base}} + P_{\text{cand}} + |R| \cdot |A|)$. If $|R| \cdot |A| > 2500$, pre-bucket by `type_mask` to keep matching sub-millisecond.
- **Space:** $O(P_{\text{base}} + P_{\text{cand}})$.

### 2.6 Failure Modes
- **Semantic inversion with identical shape and type:** If a boolean `is_disabled` is replaced by `is_enabled` with the same name or if `amount` switches currency (USD $\to$ EUR) within the same numeric range, structural/statistical drift cannot detect it (`UNKNOWN` without domain assertions).

---

## 3. Semantic Compatibility Assessment (`Algorithm 3: SemanticCompatibilityClassifier`)

### 3.1 Inputs
- `drift_report: &DriftReport`
- `consumer_contract: Option<&ConsumerExpectations>` (set of consumed paths, expected status codes, strictness flags; if `None`, assume full-surface contract per Hyrum's Law).

### 3.2 Outputs
- `classification: CompatibilityClass` $\in \{\text{NON\_BREAKING}, \text{SOFT\_BREAKING}, \text{AMBIGUOUS}, \text{HARD\_BREAKING}\}$
- `confidence: f64` $\in [0.0, 1.0]$
- `event_verdicts: Vec<EventVerdict>` (per-event class, confidence, rationale)

### 3.3 Classification Rules & Confidence Formulas

#### Deterministic Rule Mapping
| Drift Event | Condition | Class | Base Signal Strength ($S_{\text{sig}}$) |
| :--- | :--- | :--- | :---: |
| `FieldAdded` (response) | `strict_additional_props == false` | `NON_BREAKING` | `0.98` |
| `FieldAdded` (request, required) | No deterministic default | `HARD_BREAKING` | `0.97` |
| `FieldRemoved` | Path unconsumed by any consumer | `NON_BREAKING` | `0.92` |
| `FieldRemoved` | Path consumed, no rename match | `HARD_BREAKING` | `0.96` |
| `FieldAmbiguousAbsence` | $P_{\text{chance}} > 0.05$ | `AMBIGUOUS` | `0.55` |
| `FieldRenamedCandidate` | $\text{sim} \ge 0.88 \land \text{margin} \ge 0.15 \land \text{type\_compat}$ | `SOFT_BREAKING` | $\text{sim}$ |
| `FieldRenamedCandidate` | $0.75 \le \text{sim} < 0.88 \lor \text{margin} < 0.15$ | `AMBIGUOUS` | $\text{sim} \cdot 0.80$ |
| `TypeWidened` | `Int -> Float` (within $2^{53}$) or `Int -> NumericString` | `SOFT_BREAKING` | `0.92` |
| `TypeIncompatible` | e.g., `Bool -> Object`, `String -> Array` | `HARD_BREAKING` | `0.98` |
| `NullabilityWidened` | Consumed required field becomes nullable | `SOFT_BREAKING` (if safe fallback) / `HARD_BREAKING` | `0.90` |
| `EnvelopeWrapped` / `Unwrapped` | Path overlap $\ge 0.80$ | `SOFT_BREAKING` | `0.93` |
| `AuthSchemeChanged` / `401`/`403` | Any auth/trust-boundary shift | `HARD_BREAKING` | `0.99` |
| `SuccessCodeChanged` | `200 <-> 201` with identical body shape | `SOFT_BREAKING` | `0.91` |
| `NewErrorCodeIntroduced` / `5xx` spike | Unhandled `4xx`/`5xx` | `HARD_BREAKING` | `0.97` |
| `LatencyEnvelopeBreach` | Exceeds consumer SLA / timeout | `HARD_BREAKING` (SLA) / `NON_BREAKING` (within SLA) | `0.88` |

#### Confidence Formula
For each event $e$:
$$C(e) = S_{\text{sig}}(e) \cdot \left(1 - (1 - p_{\text{base}})^{N_{\text{cand}}}\right) \cdot \min\left(1.0,\ \frac{N_{\text{cand}}}{10}\right)^{\!0.25}$$
*(For additive/auth/type-incompatible events with $N_{\text{cand}} \ge 1$ and deterministic observation, the binomial absence term is $1.0$.)*

Overall verdict uses **worst-case severity** and **weakest-link confidence** across all non-`NON_BREAKING` events:
- Severity order: `NON_BREAKING` $<$ `SOFT_BREAKING` $<$ `AMBIGUOUS` $<$ `HARD_BREAKING`.
- Overall confidence: $C_{\text{total}} = \min_{e \in \text{breaking\_or\_ambiguous}} C(e)$ (or $\min_e C(e)$ if all are `NON_BREAKING`).

#### Explicit Confidence Thresholds
- **[RECOMMENDATION] $C_{\text{total}} \ge 0.90$ (High Confidence):** Autonomous classification; if `SOFT_BREAKING`, eligible for autonomous adapter synthesis + regression validation (Algorithms 5 & 6).
- **[RECOMMENDATION] $0.70 \le C_{\text{total}} < 0.90$ (Medium Confidence):** If `SOFT_BREAKING`, synthesize candidate adapter **only** and gate promotion behind human approval or additional probing.
- **[RECOMMENDATION] $C_{\text{total}} < 0.70$ (Low Confidence):** Override classification to `AMBIGUOUS`, block adapter generation, and trigger targeted re-probing ($N_{\text{cand}} \ge 20$).

#### False-Positive vs. False-Negative Trade-off
- **[RECOMMENDATION]** Because a **false negative** (classifying a breaking change as `NON_BREAKING`) causes silent production failures while a **false positive** causes a review alert, the classifier is intentionally **recall-biased** on breaking changes:
  - Missing `consumer_contract` defaults to full-surface protection (Hyrum's Law).
  - Narrow rename margins ($< 0.15$) or small sample counts ($N_{\text{cand}} < 5$) degrade to `AMBIGUOUS` rather than guessing `SOFT_BREAKING` or `NON_BREAKING`.

### 3.4 Edge Cases, Complexity & Failure Modes
- **Edge Cases:** Simultaneous `FieldAdded` + `FieldRemoved` on unrelated fields (no rename match) $\rightarrow$ `HARD_BREAKING` dominates `NON_BREAKING`.
- **Complexity:** $O(|E|)$ where $|E|$ is the number of drift events.
- **Failure Modes:** Over-classification as `HARD_BREAKING` when `consumer_contract` is absent and an unconsumed field is removed (mitigated by registering consumer field projections in SQLite).

---

## 4. Dependency Impact Scoring (`Algorithm 4: BlastRadiusImpactScorer`)

### 4.1 Inputs
- `graph: &DependencyGraph` (stored in SQLite `rusqlite`):
  - Directed edges `Consumer(i) -> Endpoint(e) -> FieldPath(j)` and optional `Consumer(i) -> Consumer(k)` for transitive service-to-service calls.
  - Consumer attributes:
    - `criticality` $c_i \in [0.1, 1.0]$ (e.g., Auth/Checkout $= 1.0$, Core UI $= 0.7$, Internal Analytics $= 0.2$).
    - `traffic_weight` $v_i \in (0, 1]$ ($\sum_i v_i = 1.0$).
    - `fallback_factor` $f_i \in \{\text{None} = 1.0,\ \text{StaleCache} = 0.5,\ \text{GracefulDegrade} = 0.25\}$.
  - Field-edge attribute: `usage_depth` $d_{ij} \in \{\text{Key/Auth} = 1.0,\ \text{BusinessLogic} = 0.8,\ \text{Display} = 0.4,\ \text{LogOnly} = 0.1\}$.
- `verdicts: &[EventVerdict]`

### 4.2 Outputs
- `impact_score: f64` $\in [0.0, 100.0]$
- `severity_tier`: `P0_CRITICAL` ($\ge 75$), `P1_HIGH` ($[50, 75)$), `P2_MEDIUM` ($[25, 50)$), `P3_LOW` ($< 25$).
- `consumer_impacts: Vec<(ConsumerId, f64)>` (sorted descending).
- `blast_radius_fraction: f64` $= \frac{|\{i : \text{Impact}_i > 0\}|}{|\text{TotalConsumers}|}$.

### 4.3 Formulas
1. **Event Severity Weight:** $w(\text{NON\_BREAKING}) = 0.0$, $w(\text{SOFT\_BREAKING}) = 0.45$, $w(\text{AMBIGUOUS}) = 0.75$, $w(\text{HARD\_BREAKING}) = 1.0$.
2. **Per-Consumer Noisy-OR Impact** (bounds impact in $[0, 1]$ while monotonically compounding multiple broken fields):
   $$\text{DirectImpact}_i = c_i \cdot f_i \cdot \left(1 - \prod_{j \in F_i \cap F_{\text{drifted}}} \left(1 - w_j \cdot d_{ij}\right)\right)$$
3. **Transitive Propagation (with Cycle Guard):**
   Using reverse topological order on the DAG condensation (Tarjan SCC, max depth $D_{\text{graph}} = 10$, attenuation $\alpha = 0.70$):
   $$\text{TotalImpact}_i = \max\left(\text{DirectImpact}_i,\ \max_{k \in \text{upstream}(i)} \left(\alpha \cdot \text{TotalImpact}_k\right)\right)$$
4. **Aggregate Endpoint Score:**
   $$\text{RawScore} = 100 \cdot \left(0.60 \cdot \max_i \text{TotalImpact}_i + 0.40 \cdot \sum_i v_i \cdot \text{TotalImpact}_i\right)$$
   *(The $0.60 \cdot \max_i$ term guarantees that a single Tier-1 critical consumer with $\text{TotalImpact}_i \ge 0.85$ scores $\ge 51.0$, and if $v_i$ is significant, crosses $\ge 75.0$ `P0_CRITICAL`.)*

### 4.4 Edge Cases, Complexity & Failure Modes
- **Edge Case — Empty Dependency Graph:** If no consumers are registered, assign `unknown_consumer_prior = 0.5` so an unmapped breaking change never reports `impact_score = 0.0`.
- **Edge Case — Cyclic Dependencies:** Handled via Tarjan SCC condensation + visited set.
- **Complexity:** $O(V + E + \sum_i |F_i|)$.
- **Failure Mode:** Shadow consumers absent from the dependency graph underestimate blast radius (`ASSUMPTION`: gateway/proxy logs periodically sync the dependency table).

---

## 5. Safe Adapter Generation (`Algorithm 5: DeterministicAdapterSynthesizer`)

### 5.1 Inputs
- `drift_report: &DriftReport`
- `compatibility: &SemanticCompatibilityResult`
- `baseline_schema: &Value` (JSON Schema)
- `candidate_schema: &Value`

### 5.2 Outputs
- `Result<AdapterPlan, RejectionReason>`
- `AdapterPlan` is a **pure, total, terminating, side-effect-free declarative Transform AST** (no loops, no recursion, no I/O, no clock/RNG):
  ```rust
  enum TransformOp {
      MapStatus { from: u16, to: u16 }, // 2xx -> 2xx only
      UnwrapEnvelope { wrapper_key: String, lift_paths: Vec<JsonPath> },
      WrapEnvelope { wrapper_key: String },
      RenameField { from: JsonPath, to: JsonPath },
      CoerceChecked { path: JsonPath, from: PrimType, to: PrimType }, // Lossless only
      InjectDefault { path: JsonPath, value: Value }, // Optional/schema-default only
  }
  ```
- Deterministic execution order: `MapStatus -> Unwrap/WrapEnvelope -> RenameField -> CoerceChecked -> InjectDefault`.

### 5.3 Unsafe Repair Rejection Criteria (Hard Gates — NO Adapter May Be Generated)
**[RECOMMENDATION]** The synthesizer **MUST** return `Err(RejectionReason)` and refuse adapter generation if **any** of the following 7 conditions holds:
1. **`UNSAFE_AUTH_BOUNDARY`:** Any drift involves `401`/`403` status codes, `WWW-Authenticate` schemes, authorization headers, or security-token fields.
2. **`LOSSY_COERCION`:** Any required type coercion risks precision or semantic loss:
   - `Float -> Int` (truncation),
   - `Int -> Float` when $|x| > 2^{53}$ (IEEE-754 mantissa loss),
   - `Array -> Scalar` (cardinality loss),
   - `String -> Int` when candidate values fail strict radix-10 parsing.
3. **`FABRICATION_FORBIDDEN`:** A required consumed field is missing with no valid rename candidate and no explicit `default` in `baseline_schema`. **Never** fabricate defaults for IDs, monetary amounts, timestamps, or authorization booleans (e.g., `is_approved`).
4. **`AMBIGUOUS_MAPPING`:** Compatibility class is `AMBIGUOUS` or `HARD_BREAKING`, or autonomous confidence $C_{\text{total}} < 0.90$ (for auto-generation without human sign-off).
5. **`MASKING_UPSTREAM_FAILURE`:** Any rule attempting to rewrite `5xx` or `4xx` error responses into `200 OK` with synthetic payloads.
6. **`UNSAFE_MUTATION_REQUEST`:** Rewriting non-idempotent request payloads (`POST`, `PUT`, `PATCH`, `DELETE`) without explicit human approval.
7. **`NON_DETERMINISTIC_OP`:** Any transform requiring unbounded iteration, external network calls, filesystem access, or system clock/RNG reads.

### 5.4 Edge Cases, Complexity & Failure Modes
- **Edge Case — Nested Rename Inside Unwrapped Envelope:** `UnwrapEnvelope` executes before `RenameField`, and synthesized rename paths are rebased relative to the unwrapped root.
- **Complexity:** Synthesis $O(|E| + P)$; runtime execution per payload $O(S_{\text{payload}} \cdot |\text{Ops}|)$ (sub-millisecond in native Rust).
- **Failure Mode — Runtime Coercion Mismatch on Unseen Data:** If a `CoerceChecked` op encounters `"N/A"` at runtime in a `String -> Int` field, the adapter **fails closed** (returns an explicit `AdapterRuntimeError` + alert rather than silently emitting `0` or `null`).

---

## 6. Regression Validation (`Algorithm 6: ContractInvariantValidator`)

### 6.1 Inputs
- `adapter: &AdapterPlan`
- `baseline_validator: &jsonschema::Validator` (compiled from `baseline_schema`)
- `golden_baselines: &[(RequestFixture, ResponseFixture)]` (un-drifted baseline responses)
- `drifted_fixtures: &[(RequestFixture, ResponseFixture)]` (observed drifted responses)
- `negative_fixtures: &[(RequestFixture, ResponseFixture)]` (`4xx`/`5xx`, malformed/empty bodies)
- `edge_fixtures: &[(RequestFixture, ResponseFixture)]` (boundary ints $\pm 2^{53}$, `null`s, empty arrays `[]`, Unicode, missing optional fields)

### 6.2 Outputs
`ValidationVerdict`:
- `passed: bool`
- `invariant_results: Vec<(InvariantId, bool, String)>`
- `promotion_decision` $\in \{\text{PROMOTE\_AUTONOMOUS},\ \text{REQUIRE\_HUMAN\_REVIEW},\ \text{REJECT}\}$

### 6.3 Formal Invariants Checked
Every candidate adapter **must** satisfy all 6 invariants:
1. **`I1` (Baseline Schema Conformance):**
   $$\forall r \in \text{drifted\_fixtures} \cup \text{edge\_fixtures}:\ \text{baseline\_validator.is\_valid}(\text{apply}(A, r).\text{body}) = \text{true}$$
2. **`I2` (Golden No-Regression):**
   Applying $A$ to `golden_baselines` (when guarded by `drift_signature` or run directly) must preserve `100%` of baseline consumed fields and pass `baseline_validator`.
3. **`I3` (Negative-Case Preservation):**
   $$\forall neg \in \text{negative\_fixtures}:\ \text{class}(\text{apply}(A, neg).\text{status}) = \text{class}(neg.\text{status})$$
   (`401` remains `401`, `429` remains `429`, `5xx` remains `5xx` — zero error swallowing).
4. **`I4` (Determinism):**
   For every fixture $x$, two independent executions satisfy $\text{SHA256}(\text{canon}(\text{apply}(A, x))) = \text{SHA256}(\text{canon}(\text{apply}(A, x)))$.
5. **`I5` (Idempotence / Guarded Non-Reapplication):**
   $$\forall x:\ \text{apply}(A, \text{apply}(A, x)) = \text{apply}(A, x)$$
   (Enforced by making `RenameField` / `UnwrapEnvelope` no-ops when the target shape is already satisfied.)
6. **`I6` (Latency & Allocation Budget):**
   Measured over $K \ge 100$ iterations per fixture: $p_{99}(\text{exec\_time}) \le 1000\ \mu\text{s}$ and peak heap allocation $\le 4 \times \text{len}(x.\text{body})$.

### 6.4 Promotion Decision Gate
- **`PROMOTE_AUTONOMOUS`:** `I1..I6` all pass **AND** `compatibility.confidence >= 0.90` **AND** `adapter` is response-only.
- **`REQUIRE_HUMAN_REVIEW`:** `I1..I6` all pass **AND** ($0.70 \le \text{confidence} < 0.90$ **OR** `adapter` mutates request payloads).
- **`REJECT`:** Any invariant `I1..I6` fails.

### 6.5 Edge Cases, Complexity & Failure Modes
- **Edge Case — Sparse Fixture Coverage:** If `edge_fixtures` is empty, deterministically synthesize boundary fixtures from `baseline_schema` (empty arrays, `null` for nullable fields, `min`/`max` bounds).
- **Complexity:** $O((|G| + |D| + |N| + |E_{\text{edge}}|) \cdot S_{\text{avg}} \cdot |\text{Ops}|)$.
- **Failure Mode — Overfitting to Recorded Fixtures:** An adapter can pass `I1..I6` on recorded samples yet fail on an unseen production enum or malformed string. Mitigated by fail-closed runtime execution (§5.4) and continuous post-promotion drift monitoring.
