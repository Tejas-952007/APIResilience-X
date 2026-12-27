# D. Behavioural Fingerprinting (`arx-drift/src/fingerprint.rs`)

::: info What you will learn
- How APIResilience-X turns raw JSON observations into a statistical baseline.
- Why random IDs and timestamps don't cause false drift alarms.
- Why saving a baseline from mixed healthy + drifted observations causes `MISSING_FIELD_NO_SAFE_DEFAULT`.
:::

**In one sentence:** `FingerprintBuilder` summarizes healthy HTTP observations into a deterministic profile of field presence, JSON types, formats, numeric ranges, and latency quantiles.

---

## Why not just compare raw JSON strings?

Two healthy responses from the same API almost never look byte-for-byte identical: `request_id`, `created_at`, or array lengths change on every call.

<ExplainSimply
  title="Array Folding ([*]) & Ephemeral ID Filtering"
  simple="Instead of tracking every item in a list separately, APIResilience-X groups all items under [*] and automatically ignores random per-request IDs like UUIDs."
  why="This prevents normal dynamic data (like new user IDs or timestamps) from triggering false breaking-change alerts."
>
  <p><code>FingerprintBuilder</code> folds JSON arrays into canonical <code>[*]</code> paths (up to depth <code>32</code> and <code>512</code> fields) and computes Shannon entropy across string samples to tag high-entropy varying fields with <code>is_ephemeral_id = true</code>.</p>
</ExplainSimply>

---

## Common Mistake: Contaminating Your Baseline

Suppose `cust-user-1` is observed twice while healthy (`name` present) and **once after drift** (`display_name` present). If you save a baseline across all 3 observations:

| Field | Clean Baseline (2 healthy obs) | Contaminated Baseline (2 healthy + 1 drifted) |
| --- | --- | --- |
| `/name` | `100%` presence (Required) | `67%` presence (Looks optional!) |
| `/display_name` | Absent | `33%` presence (Already in baseline!) |

When drift is checked later, `/display_name` is no longer "new", and `/name` looks like an optional field — so the engine safely refuses to guess a rename.

<div class="arx-takeaway">
  <strong>Key takeaway:</strong> Always save your Baseline Fingerprint from healthy responses <em>before</em> introducing drift.
</div>

<details class="arx-deep-dive">
<summary>Deep Dive: Quantiles, MAD & Format Inference</summary>

- **Latency Statistics:** Uses nearest-rank percentiles (`latency_p50_ms`, `latency_p95_ms`, `latency_p99_ms`) and Median Absolute Deviation (`latency_mad_ms`) so a single outlier does not skew the baseline.
- **Format Inference (`FormatTag`):** Recognizes `Uuid`, `Iso8601Timestamp`, `Email`, `Uri`, `NumericString`, `BooleanString`, and `FreeText`.
- **Enum Sketches:** Collects up to `16` distinct values for low-cardinality categorical fields (`tier`, `currency`).

</details>

**Next:** See how fingerprints are compared in [Drift Intelligence](/subsystems/drift-intelligence).
