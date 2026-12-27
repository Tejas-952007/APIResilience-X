# F. Dependency Intelligence (`arx-drift/src/impact.rs`)

::: info What you will learn
- How APIResilience-X maps which internal workflows break when an external API changes.
- How an active adapter reduces blast radius from `UNPROTECTED` to `FULLY_PROTECTED`.
- How Historical Snapshot Reproduction preserves past impact results immutably.
:::

**In one sentence:** `ImpactAnalysisEngine` propagates field-level drift through your registered dependency graph to calculate exact downstream blast radius and verify adapter protection.

---

## Why map dependencies by JSON field?

If `cust-user-1` renames `/name`, a service that only reads `/id` is **unaffected**, while a workflow reading `/name` is **impacted**. Field-level edges prevent false alarms across unrelated services.

<ExplainSimply
  title="Protection Lattice & Endpoint Isolation"
  simple="If a workflow has two paths to an API and only one path is covered by an adapter, the system refuses to mark it 'Fully Protected'. And an adapter for Service A can never protect Service B."
  why="Partial protection can still fail in production; conservative precedence keeps operators honest about remaining risk."
>
  <p><code>ImpactAnalysisEngine::analyze</code> verifies <code>adapter.spec.endpoint_id == report.endpoint_id</code>, matches pointers with RFC 6901 segment boundaries (<code>/name</code> never matches <code>/name_prefix</code>), handles cycles without infinite loops, and merges diamond graphs deterministically.</p>
</ExplainSimply>

```mermaid
flowchart LR
  WF[checkout-wf P0] -->|DEPENDS_ON| CRM[crm-sync P1]
  CRM -->|READS_FIELD /name| EP[cust-user-1]
  ADP[Active Adapter] -.->|Protects /name| EP
```

<div class="arx-takeaway">
  <strong>Key takeaway:</strong> Unknown dependencies remain unknown — edges require explicit registration or persisted evidence, and past impact runs reproduce identically from immutable snapshots.
</div>

<details class="arx-deep-dive">
<summary>Deep Dive: Evidence Provenance, Diamond Merging & Snapshot SHA-256</summary>

- **Evidence Kinds (`crates/arx-core/src/models.rs`):** `ExplicitRegistration`, `ManualDeclaration`, `ConsumerContract`, `TestFixture`, `ObservedRuntimeAccess`, `AdapterTransformation`.
- **Snapshot Reproducibility:** Every run persists an `ImpactRunSnapshot` storing the drift report, graph nodes/edges, verified adapter digest, and `snapshot_sha256`. `POST /api/impact/reproduce` replays the snapshot even after live graph mutations.

</details>

**Next:** Learn how adapters are synthesized and approved in [Adapter Synthesis & Recovery](/subsystems/adapter-synthesis).
