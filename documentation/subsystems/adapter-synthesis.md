# G. Adapter Synthesis & Safe Recovery (`arx-adapter`)

::: info What you will learn
- Why APIResilience-X uses pure-data `TransformOp` rules instead of generating code.
- The 6 distinct stages from Proposal to Verified Recovery (and why none are skipped).
- Why unsafe or ambiguous changes are always rejected.
:::

**In one sentence:** `arx-adapter` synthesizes bounded, pure-data JSON translation rules verified by SHA-256 integrity, schema regression tests, and explicit human approval.

---

## Why doesn't the system just generate JavaScript or Rust code?

Generating and executing arbitrary code at runtime is a major security and reliability risk. Instead, APIResilience-X uses a **closed list of safe data operations** (`TransformOp`).

<ExplainSimply
  title="Pure-Data TransformOp AST & SHA-256 Binding"
  simple="An adapter is just a small recipe card — like 'take display_name and put it into name'. Before it can run, the system fingerprints the recipe with SHA-256 so nobody can tamper with it after you approve it."
  why="No arbitrary scripts can execute, and an approved adapter cannot be silently altered before activation."
>
  <p><code>AdapterSynthesizer</code> emits <code>TransformOp</code> variants (<code>RenameField</code>, <code>CopyField</code>, <code>SetDefault</code>, envelope shifts) with a canonical <code>artifact_sha256</code>. <code>RestrictedTransformInterpreter</code> re-verifies <code>artifact_sha256</code> immediately before transforming any response.</p>
</ExplainSimply>

## The 6-Stage Lifecycle

```mermaid
stateDiagram-v2
  [*] --> Proposed: 1. Propose
  Proposed --> Validated: 2. Validate AST + SHA-256
  Validated --> RegressionPassed: 3. Run Regression
  RegressionPassed --> Approved: 4. Human Approval
  Approved --> Active: 5. Human Activation
  Active --> RolledBack: Rollback
  Proposed --> Rejected: Unsafe / Ambiguous
```

<div class="arx-security">
  <strong>Security boundary:</strong> Proposal, Validation, Regression, Approval, and Activation are separate gates. The system <strong>never</strong> auto-approves or auto-activates an adapter, and <code>SchemaFieldRemoved</code>, <code>AuthSchemeChanged</code>, and <code>NumericScaleShifted</code> are always rejected.
</div>

<div class="arx-takeaway">
  <strong>Key takeaway:</strong> Every active adapter is bounded, schema-tested, SHA-256 verified, and explicitly approved by a named human operator.
</div>

<details class="arx-deep-dive">
<summary>Deep Dive: Interpreter Limits, i64 Precision Guard & Wildcard Rejection</summary>

- **Sandbox Limits (`crates/arx-adapter/src/validator.rs`):** Enforces max operation count, payload size, and nesting depth.
- **Integer-to-Float Precision Guard (`interpreter.rs`):** Protects `i64` values beyond ±$2^{53}$ from silent precision loss.
- **Wildcard Pointers:** Unsupported `[*]` pointers inside `TransformOp` are explicitly rejected at validation rather than silently ignored as no-ops.

</details>

**Next:** Walk through a complete example in [Worked Rename Example](/subsystems/rename-walkthrough).
