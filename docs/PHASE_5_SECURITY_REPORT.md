# Phase 5 Security Report — APIResilience-X

## 1. Security & Correctness Invariants

- **Bounded Graph & Traversal:** `SqliteStore` enforces `MAX_GRAPH_NODES = 10_000`, `MAX_GRAPH_EDGES = 50_000`, `confidence in [0.0, 1.0]`, and self-loop rejection. `ImpactAnalysisEngine` bounds propagation to `MAX_HOPS = 16` with iterative cycle-safe relaxation (zero recursion).
- **Adapter Protection Integrity:** `arx impact analyze` invokes `SqliteStore::verify_active_adapter_ready`, guaranteeing that `PROPOSED`, `VALIDATED`, `REJECTED`, `ROLLED_BACK`, or tampered adapters NEVER count as active protection.
- **No Fabricated Dependencies:** Unmapped endpoints and low-confidence edges (`< 0.50`) are explicitly marked unknown rather than guessed.
- **Auditability:** `arx dependency register` and `arx impact analyze` append hash-chained audit entries and propagate any audit write failure as `ExitCode::FAILURE`.
