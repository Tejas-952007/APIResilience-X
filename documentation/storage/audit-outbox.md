# H2. Audit Hash Chain & Transactional Outbox

::: info What you will learn
- How APIResilience-X prevents database state and audit logs from getting out of sync.
- How SHA-256 hash chaining detects tampering in `arx-audit.jsonl`.
:::

**In one sentence:** Every mutation writes an `audit_outbox` record inside the same SQLite transaction and flushes idempotently into a SHA-256 hash-chained JSONL log.

---

<ExplainSimply
  title="Transactional Outbox & Hash Chaining"
  simple="First, SQLite saves both your change and a 'receipt to log' together in one atomic step. Then a flusher writes that receipt into the audit file, linking each line's fingerprint to the previous line like a chain."
  why="Even if the process crashes mid-way, no audit event is silently lost, and editing any past line immediately breaks the chain."
>
  <p><code>SqliteStore</code> commits <code>audit_outbox</code> rows (<code>PENDING → IN_FLIGHT → DELIVERED / DEAD_LETTER</code>) atomically with business state, then <code>JsonlAuditSink::append_idempotent</code> acquires <code>AuditFileLock</code> and deduplicates via <code>_outbox_id</code>.</p>
</ExplainSimply>

```mermaid
stateDiagram-v2
  [*] --> PENDING: Committed in same SQLite TX
  PENDING --> IN_FLIGHT: Claimed by flusher
  IN_FLIGHT --> DELIVERED: append_idempotent(_outbox_id) OK
  IN_FLIGHT --> PENDING: Transient failure (retryable)
  IN_FLIGHT --> DEAD_LETTER: Attempts >= threshold
```

<div class="arx-takeaway">
  <strong>Key takeaway:</strong> Any deleted, reordered, or edited audit line is immediately flagged as <code>AUDIT BROKEN</code> in the Control Plane, CLI, and TUI.
</div>
