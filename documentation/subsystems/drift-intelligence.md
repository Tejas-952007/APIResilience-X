# E. Drift Intelligence (`arx-drift`)

::: info What you will learn
- The 3 dimensions of drift (Structural, Semantic, Operational).
- How `name -> display_name` rename matching works without guessing.
- What `NON_BREAKING`, `SOFT_BREAKING`, `HARD_BREAKING`, and `AMBIGUOUS` mean.
:::

**In one sentence:** `BehaviouralDriftEngine` compares a new observation window against your baseline fingerprint and classifies every change with an explainable rationale.

---

## How does the engine tell a rename from a deletion?

When `/name` disappears and `/display_name` appears, the engine doesn't blindly assume they are the same field.

<ExplainSimply
  title="Jaro-Winkler + Type-Jaccard Rename Matching"
  simple="The engine checks both how similar the field names look (name vs display_name) and whether they hold the same kind of data (both are text strings). If it's a clear winner, it marks it as a rename; if it's uncertain, it asks a human."
  why="Guessing a wrong rename (like mapping price to tax) would silently corrupt your application's data."
>
  <p><code>match_renames</code> in <code>crates/arx-drift/src/structural.rs</code> scores <code>(removed, added)</code> pairs using normalized Jaro-Winkler similarity, token containment, and JSON type-Jaccard overlap. It emits <code>SoftBreaking</code> only when <code>sim &gt;= 0.85</code> and <code>margin &gt;= 0.12</code> over the runner-up.</p>
</ExplainSimply>

## Compatibility Classifications

| Classification | What It Means | Example |
| --- | --- | --- |
| `NON_BREAKING` | Safe additive field or filtered ephemeral noise | New optional `nickname` |
| `SOFT_BREAKING` | Lossless rename or envelope shift an adapter can fix | `name` → `display_name` |
| `HARD_BREAKING` | Required field removed, incompatible type, or scale shift | `email` deleted or cents → dollars |
| `AMBIGUOUS` | Insufficient evidence or sparse optional field absence | Optional field missing in 1 sample |

<div class="arx-takeaway">
  <strong>Key takeaway:</strong> When evidence is ambiguous or lossy, APIResilience-X classifies it as <code>AMBIGUOUS</code> or <code>HARD_BREAKING</code> rather than guessing.
</div>

<details class="arx-deep-dive">
<summary>Deep Dive: Binomial Sparse-Absence Gate, Semantic & Operational Drift</summary>

- **Binomial Sparse-Absence Gate (`structural.rs`):** For unmatched removed fields with `presence_ratio < 1.0`, computes `P_chance = (1 - presence_ratio)^n_cand`. If `P_chance > 0.05`, emits `FieldAmbiguousAbsence` (`Ambiguous`) instead of `SchemaFieldRemoved` (`HardBreaking`).
- **Semantic Drift (`semantic.rs`):** Detects `integer -> number` widening (`SoftBreaking`), incompatible `TypeChanged` (`HardBreaking`), `FormatChanged`, and 10×/100× `NumericScaleShifted` (`HardBreaking`).
- **Operational Drift (`operational.rs`):** Tracks `401/403` (`AuthSchemeChanged`), `429` (`RateLimitChanged`), `5xx` (`ServerErrorSpike`), and `p95`/MAD latency spikes while ignoring volatile headers (`date`, `etag`, `x-request-id`, `traceparent`).

</details>

**Next:** Trace downstream blast radius in [Dependency Intelligence](/subsystems/dependency-intelligence).
