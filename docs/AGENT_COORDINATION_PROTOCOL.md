# Agent Coordination Protocol — APIResilience-X

**Owner:** Master Orchestrator  
**Date:** 2026-12-26

---

## 1. Execution Waves & Dependency Order

To prevent conflicting assumptions while maximizing safe parallelism:
1. **Wave 1 (Independent Discovery & Feasibility):**
   - **Agent A (Research & Skill Auditor)** and **Agent B (Systems & Blood Engineer)** execute in parallel.
   - **Gate:** Master Orchestrator inspects `SYSTEMS_AGENT_REPORT.md` and `RESEARCH_AGENT_REPORT.md` and locks the authoritative technology stack (**Native Rust `rustc 1.100.1` / `cargo 1.100.1`**) before Wave 2 begins.
2. **Wave 2 (Coordinated Specification):**
   - **Agents C, D, E, and F** execute in parallel, each receiving the locked Wave 1 technology stack verbatim in a self-contained prompt.
   - Each agent writes **only** to its isolated report file under `docs/agents/`.
3. **Wave 3 (Cross-Check & Consolidation):**
   - Master Orchestrator reads all 6 reports, detects cross-report contradictions (naming, score bands, DSL operations, security limits), resolves them in the authoritative specification (`docs/PROJECT_SPECIFICATION.md`), and records every resolution in the Decision Log.

---

## 2. File Isolation & Parallelism Rules

- **Strict Single-Writer Rule:** Every parallel subagent owns exactly one output file (`docs/agents/<ROLE>_REPORT.md`). Zero shared-file edits during parallel waves.
- **Phase 1+ Code Implementation Rule:** When parallelizing code implementation in Phase 1+, assign either disjoint crate directories (`crates/arx-probe/` vs `crates/arx-drift/`) or isolated `git worktree` branches (`using-git-worktrees`) with a single integration pass by the Master Orchestrator.

---

## 3. Quality Control & Evidence Standard

Every technical claim in every deliverable MUST carry one of six explicit epistemic labels:
- `VERIFIED FACT` — Directly observed in repository metadata, local files, or official documentation.
- `TESTED RESULT` — Directly executed on this host via command/test output.
- `RECOMMENDATION` — Engineering design choice grounded in verified facts.
- `ASSUMPTION` — Explicit premise not yet tested in runtime code.
- `UNKNOWN` — Information not available or deferred to Phase 1+.
- `BLOCKER` — Hard constraint preventing a proposed path (e.g., Blood's unaudited TLS).

Any fabricated test result, unsupported technology claim, unverified skill compatibility, duplicate skill, or placeholder implementation is **rejected**.

---

## 4. Phase 0 Decision Log

| Decision ID | Topic | Conflict / Question | Authoritative Resolution | Rationale |
| :--- | :--- | :--- | :--- | :--- |
| **DEC-001** | Core Systems Language | Blood vs. Rust | **NO-GO** on Blood; **GO** on Native Rust (`rustc 1.100.1` / `cargo 1.100.1`) | Blood has unaudited pre-alpha TLS, ownership-checker soundness gaps, and no local compiler/clang (`SYSTEMS_AGENT_REPORT.md`). |
| **DEC-002** | GitHub Skill Installation | Install candidate repos in Phase 0? | **Defer to Phase 1** (0 installed in Phase 0) | 16 global skills already cover Phase 0 workflows; cherry-picked pure-Markdown skills require user approval (`GITHUB_SKILLS_AUDIT.md`). |
| **DEC-003** | Compatibility Lattice Naming | Agent C (`Compatible`/`AdditiveOnly`/`BehaviouralWarning`/`Breaking`) vs. Agent D (`NON_BREAKING`/`SOFT_BREAKING`/`AMBIGUOUS`/`HARD_BREAKING`) | Adopt **Agent D's 4-state lattice** (`NON_BREAKING`, `SOFT_BREAKING`, `AMBIGUOUS`, `HARD_BREAKING`) | Cleaner separation of recoverable (`SOFT_BREAKING`) vs. uncertain (`AMBIGUOUS`) vs. unrecoverable (`HARD_BREAKING`). |
| **DEC-004** | Impact Score Bands (`0..=100`) | Agent D (`P1` 50–74, `P0` >=75) vs. Agent F (`HIGH_ADAPTABLE` 50–79, `CRITICAL` 80–100) | Unify bands: `0–24` (`P3_LOW`), `25–49` (`P2_MEDIUM`), `50–79` (`P1_HIGH / HIGH_ADAPTABLE`), `80–100` (`P0_CRITICAL`) | Aligns QA Scenarios S1, S2, S5, S6 (`55–79`) cleanly into `P1_HIGH / HIGH_ADAPTABLE` without ambiguity. |
| **DEC-005** | Autonomous `TransformOp` Scope | Agent C included `InjectHeader` & `MapEnum`; Agent D/E restrict autonomous ops | Autonomous Tier 0 DSL restricted to `MapStatus` (`2xx->2xx`), `UnwrapEnvelope`, `WrapEnvelope`, `RenameField`, `CoerceChecked` (lossless), `InjectDefault` (optional only); `MapEnum` & non-secret `InjectHeader` require **Tier 2 Human Approval** | Enforces Security `INV-4.1` and QA `U1–U5` fail-closed guarantees. |
| **DEC-006** | JSON Depth Limits | Agent D (`D_max = 32` in `ShapeTrie`) vs. Agent E (`depth <= 64` parser cap) | Enforce **`depth <= 64`** at `serde_json` ingestion (`INV-1.6`) and **`D_max = 32`** truncation in `ShapeTrie` | Both limits are complementary (`32 <= 64`). |
