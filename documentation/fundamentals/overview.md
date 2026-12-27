# Overview & The Undocumented API Problem

::: info What you will learn
- Why undocumented API changes break production systems silently.
- How APIResilience-X detects, explains, and safely recovers from drift.
- Where the strict safety boundaries are (and what the system refuses to do).
:::

**In one sentence:** APIResilience-X watches live HTTP responses, learns what normal behaviour looks like, maps which internal workflows are affected when an API changes, and recovers compatibility using verified, human-approved data translations.

---

## Why does this matter?

Imagine your checkout service calls a Customer API expecting `{"name": "Ada Lovelace"}`. Overnight, the upstream team renames `"name"` to `"display_name"` — **without updating their OpenAPI docs** and while still returning `HTTP 200 OK`.

Your monitoring shows green `200`s, yet every customer profile downstream breaks.

<ExplainSimply
  title="What is API Drift?"
  simple="API Drift is when an external API quietly changes what it sends back (like renaming a field or changing dollars to cents) without telling your team."
  why="Because the server still returns HTTP 200 OK, traditional uptime monitors miss it until your users hit broken screens or wrong calculations."
>
  <p>Technically, behavioural drift is any statistically significant divergence across <strong>structural</strong> (keys/types), <strong>semantic</strong> (formats/scales/enums), or <strong>operational</strong> (status codes/latency) dimensions compared to a learned <code>BehaviourFingerprint</code>.</p>
</ExplainSimply>

---

## A Real Example: Customer API Rename & Recovery

1. **Healthy Baseline:** `GET /users/usr_1` returns `{"id":"usr_1","name":"Ada Lovelace","email":"ada@example.com"}`.
2. **Undocumented Change:** Upstream deploys `{"id":"usr_1","display_name":"Ada Lovelace","email":"ada@example.com"}`.
3. **Drift Detected:** `BehaviouralDriftEngine` pairs `/name` ↔ `/display_name` as `FieldRenamed` (`SoftBreaking`).
4. **Blast Radius Mapped:** `ImpactAnalysisEngine` sees `crm-sync` and `checkout-wf` read `/name` and marks them `UNPROTECTED`.
5. **Safe Recovery:** `AdapterSynthesizer` proposes `display_name -> name`. After AST validation, schema regression, and **your explicit approval**, responses translate back cleanly.

<div class="arx-takeaway">
  <strong>Key takeaway:</strong> You get automated detection and impact tracing, paired with human-approved, zero-code-execution recovery.
</div>

<details class="arx-deep-dive">
<summary>Deep Dive: Trust Boundaries & Non-Negotiable Safety Rules</summary>

| Boundary | Enforcement | Source |
| --- | --- | --- |
| **No Arbitrary Code Execution** | Adapters are pure-data `TransformOp` ASTs executed by `RestrictedTransformInterpreter`. | `crates/arx-adapter/src/interpreter.rs` |
| **No Unsafe Auto-Recovery** | `HardBreaking` changes (`SchemaFieldRemoved`, `AuthSchemeChanged`, `NumericScaleShifted`) are rejected. | `crates/arx-adapter/src/synthesizer.rs` |
| **Human-in-the-Loop Activation** | Approval requires passing validation, passing regression, and a validated human `actor`. | `crates/arx-cli/src/api.rs` |
| **Fail-Closed SSRF Policy** | Private/loopback/metadata IPs are blocked by default unless `--allow-local-http` is set. | `crates/arx-probe/src/lib.rs` |

</details>

**Next:** Read [Operating Model & Goals](/fundamentals/operating-model) or jump to [Six-Crate Rust Workspace](/architecture/workspace).
