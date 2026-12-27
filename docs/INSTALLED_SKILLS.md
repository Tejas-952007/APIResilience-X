# Installed & Approved Candidate Skills — APIResilience-X

**Owner:** Master Orchestrator  
**Last Updated:** 2026-12-26  
**Target Structure:** `.agents/skills/<skill-name>/SKILL.md`

---

## 1. Phase 0 Installation Status

**Zero project-local skills were installed into `.agents/skills/` during Phase 0.**

- **Global Baseline Already Active (`/home/tejas/.agents/skills/`):**
  16 skills are already installed globally (`brainstorming`, `dashboard-design`, `diagnosing-superpowers`, `dispatching-parallel-agents`, `executing-plans`, `finishing-a-development-branch`, `receiving-code-review`, `requesting-code-review`, `subagent-driven-development`, `systematic-debugging`, `test-driven-development`, `using-git-worktrees`, `using-superpowers`, `verification-before-completion`, `writing-plans`, `writing-skills`).
- **Governance Decision:** No external skill installation was required to complete Phase 0 architecture, algorithm, security, and QA specifications. Installing external skills requires explicit user approval and is deferred to Phase 1.

---

## 2. Vetted Candidate Skills (Uninstalled — Pending User Approval for Phase 1)

If approved for Phase 1, only these exact pure-Markdown `SKILL.md` directories (no `install.sh`, no `PreToolUse` hooks, no runtime bridges) should be copied into `.agents/skills/<skill-name>/SKILL.md`:

| Skill Name | Source Repository | Pinned Commit SHA | Purpose | Target Installation Path | License | Verification Status |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `contract-first` | `affaan-m/ECC` (`skills/contract-first`) | `88e768f5966094ce7ee163d205ce61c0a566ae31` | OpenAPI / JSON Schema contract governance | `.agents/skills/contract-first/SKILL.md` | MIT | Audited, Uninstalled (Deferred to Phase 1) |
| `api-design` | `affaan-m/ECC` (`skills/api-design`) | `88e768f5966094ce7ee163d205ce61c0a566ae31` | REST status, pagination, error shapes | `.agents/skills/api-design/SKILL.md` | MIT | Audited, Uninstalled (Deferred to Phase 1) |
| `api-connector-builder` | `affaan-m/ECC` (`skills/api-connector-builder`) | `88e768f5966094ce7ee163d205ce61c0a566ae31` | Adapter/connector generation patterns | `.agents/skills/api-connector-builder/SKILL.md` | MIT | Audited, Uninstalled (Deferred to Phase 1) |
| `api-and-interface-design` | `addyosmani/agent-skills` (`skills/api-and-interface-design`) | `702dac3bb2282d8c88c003acb15070e21331cd08` | Hyrum's Law & observable behavior contracts | `.agents/skills/api-and-interface-design/SKILL.md` | MIT | Audited, Uninstalled (Deferred to Phase 1) |
| `deprecation-and-migration` | `addyosmani/agent-skills` (`skills/deprecation-and-migration`) | `702dac3bb2282d8c88c003acb15070e21331cd08` | Expand/contract & zero-downtime migrations | `.agents/skills/deprecation-and-migration/SKILL.md` | MIT | Audited, Uninstalled (Deferred to Phase 1) |
| `domain-modeling` | `mattpocock/skills` (`skills/engineering/domain-modeling`) | `688f28b1fffc493a91d0d92f4a41ec1a8a853194` | Bounded contexts, glossary, ADRs | `.agents/skills/domain-modeling/SKILL.md` | MIT | Audited, Uninstalled (Deferred to Phase 1) |
| `codebase-design` | `mattpocock/skills` (`skills/engineering/codebase-design`) | `688f28b1fffc493a91d0d92f4a41ec1a8a853194` | Deep modules, seams, adapter interfaces | `.agents/skills/codebase-design/SKILL.md` | MIT | Audited, Uninstalled (Deferred to Phase 1) |
| `openapi-to-application-code` | `github/awesome-copilot` (`skills/openapi-to-application-code`) | `72b50b3a8e3730d0d4f715cb8202740894414f74` | OpenAPI spec & auth schema analysis | `.agents/skills/openapi-to-application-code/SKILL.md` | MIT | Audited, Uninstalled (Deferred to Phase 1) |
| `security-review` | `github/awesome-copilot` (`skills/security-review`) | `72b50b3a8e3730d0d4f715cb8202740894414f74` | Data-flow security review checklist | `.agents/skills/security-review/SKILL.md` | MIT | Audited, Uninstalled (Deferred to Phase 1) |
| `rust-api-design` | `rewrite-rs/skills` (`skills/rust/rust-api-design`) | `3401e9684565e101c8da6c196f66c01160f77c9a` | Rust public API surface & semver breakage | `.agents/skills/rust-api-design/SKILL.md` | BSD-3-Clause | Audited, Uninstalled (Deferred to Phase 1) |
| `type-driven-design` | `rewrite-rs/skills` (`skills/rust/type-driven-design`) | `3401e9684565e101c8da6c196f66c01160f77c9a` | Rust newtypes & compile-time invariants | `.agents/skills/type-driven-design/SKILL.md` | BSD-3-Clause | Audited, Uninstalled (Deferred to Phase 1) |
