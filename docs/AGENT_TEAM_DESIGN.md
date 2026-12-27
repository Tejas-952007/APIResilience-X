# Agent Team Design — APIResilience-X

**Owner:** Master Orchestrator  
**Date:** 2026-12-26  
**Runtime Mechanism:** Native Antigravity Custom Subagents (`define_subagent` / `invoke_subagent`)

---

## 1. Orchestration Topology

APIResilience-X uses a **Hub-and-Spoke Master Orchestrator** topology:
- The **Master Orchestrator** owns the authoritative specification, technology stack decisions, cross-agent conflict resolution, skill governance, and final quality gate.
- Six **Specialist Subagents** operate in isolated scopes with self-contained prompts and write exclusively to their assigned `docs/agents/<ROLE>_REPORT.md` deliverables.

```mermaid
flowchart TD
    M["Master Orchestrator"] --> A["Agent A: Research & Skill Auditor"]
    M --> B["Agent B: Systems & Blood Engineer"]
    M --> C["Agent C: Architecture Engineer"]
    M --> D["Agent D: Algorithm Engineer"]
    M --> E["Agent E: Security Engineer"]
    M --> F["Agent F: QA & Demo Engineer"]
    A --> M
    B --> M
    C --> M
    D --> M
    E --> M
    F --> M
```

---

## 2. Specialist Agent Roster

| Agent | Subagent Type Name | Mission | Isolated Deliverable | Tool & Write Scope |
| :--- | :--- | :--- | :--- | :--- |
| **Master Orchestrator** | *(Primary Session)* | Architecture ownership, coordination, conflict resolution, final verification | `docs/PROJECT_SPECIFICATION.md`, `docs/GITHUB_SKILLS_AUDIT.md`, `docs/INSTALLED_SKILLS.md`, `docs/AGENT_TEAM_DESIGN.md`, `docs/AGENT_COORDINATION_PROTOCOL.md` | Full coordination & verification |
| **Agent A — Research & Skill Auditor** | `resilience-research-auditor` | Audit GitHub Agent Skills repos, verify Antigravity compatibility, licenses, and security risks | `docs/agents/RESEARCH_AGENT_REPORT.md` | Read-only `gh api` / `search_web`; write restricted to assigned report |
| **Agent B — Systems & Blood Engineer** | `resilience-systems-engineer` | Verify Blood compiler/ecosystem feasibility on Linux and recommend fallback stack | `docs/agents/SYSTEMS_AGENT_REPORT.md` | Local toolchain checks (`rustc`, `cargo`, `gcc`, `sqlite3`, `bwrap`); write restricted to assigned report |
| **Agent C — Architecture Engineer** | `resilience-architecture-engineer` | Design modular monolith crate boundaries, traits, DTOs, dependency graph, and storage | `docs/agents/ARCHITECTURE_AGENT_REPORT.md` | Write restricted to assigned report |
| **Agent D — Algorithm Engineer** | `resilience-algorithm-engineer` | Specify deterministic fingerprinting, drift detection, compatibility, impact, adapter synthesis, and validation algorithms | `docs/agents/ALGORITHM_AGENT_REPORT.md` | Write restricted to assigned report |
| **Agent E — Security Engineer** | `resilience-security-engineer` | Threat-model trust boundaries and define fail-closed invariants, sandboxing, approval gates, and rollback | `docs/agents/SECURITY_AGENT_REPORT.md` | Write restricted to assigned report |
| **Agent F — QA & Demo Engineer** | `resilience-qa-engineer` | Define measurable release gates, 8 API change scenarios, false-positive/unsafe-repair suites, and offline demo | `docs/agents/QA_AGENT_REPORT.md` | Write restricted to assigned report |

---

## 3. Authority Boundaries

No specialist subagent may independently:
- Change the approved core technology stack (e.g., overriding the Rust vs. Blood verdict).
- Edit another agent's deliverable or master specification files.
- Install system packages or external Agent Skills without explicit user permission.
- Approve unsafe adapter execution or weaken fail-closed security invariants.
