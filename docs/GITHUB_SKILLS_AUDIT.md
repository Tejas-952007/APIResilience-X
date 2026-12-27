# GitHub Agent Skills Audit — APIResilience-X (Phase 0)

**Owner:** Master Orchestrator (consolidated from `docs/agents/RESEARCH_AGENT_REPORT.md`)  
**Audit Date:** 2026-12-26  
**Workspace:** `/home/tejas/APIResilience-X`

> **Quality Control Legend:** `VERIFIED FACT` | `TESTED RESULT` | `RECOMMENDATION` | `ASSUMPTION` | `UNKNOWN` | `BLOCKER`

---

## 1. Audit Methodology & Governance Rules

- **[VERIFIED FACT]** All repository metadata (stars, default branch, last pushed date, commit SHA, license, directory structure, `SKILL.md` frontmatter, hooks, and install scripts) was fetched live via `gh api` during Phase 0 (`docs/agents/RESEARCH_AGENT_REPORT.md`).
- **[VERIFIED FACT]** 16 global skills are already installed in `/home/tejas/.agents/skills/` (15 matching `obra/superpowers` plus `dashboard-design`).
- **[RECOMMENDATION]** **Zero-Duplication & Least-Privilege Policy:**
  1. Never bulk-install an entire repository or execute unknown `install.sh` / `setup` scripts.
  2. Never duplicate skills already present in `/home/tejas/.agents/skills/`.
  3. Prefer pure-Markdown `SKILL.md` cherry-picks pinned to an exact commit SHA, with zero `PreToolUse` hook overrides or external runtime bridges.
  4. Require explicit user approval before copying any external skill into `.agents/skills/<skill-name>/SKILL.md`.

---

## 2. Candidate Repository Evaluation Matrix

| Repository | Stars | Last Updated (UTC) | Pinned Commit SHA | Relevant Skills | License | Antigravity / Agent Skills Compatibility | Security Findings | Recommendation | Phase 0 Installation Decision |
| :--- | ---: | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| [obra/superpowers](https://github.com/obra/superpowers) | 344,060 | 2026-12-25T21:18:50Z | `522986dabe61efd8bee711a6ffe30df679cf6195` | All 15 workflow skills | MIT | **High** (`.antigravity-plugin/`, `GEMINI.md`, `SKILL.md`) | `hooks/session-start` reads local `SKILL.md` via shell builtins; clean | Already installed globally (15/16 skills in `/home/tejas/.agents/skills/`) | **DO NOT INSTALL** (Duplicate) |
| [mattpocock/skills](https://github.com/mattpocock/skills) | 357,964 | 2026-12-23T14:30:54Z | `688f28b1fffc493a91d0d92f4a41ec1a8a853194` | `skills/engineering/domain-modeling`, `skills/engineering/codebase-design` | MIT | **Medium-High** (`SKILL.md` YAML; nested under `skills/engineering/`) | `code-review` couples to `/setup-matt-pocock-skills`; `domain-modeling` & `codebase-design` are clean Markdown | High value for bounded contexts, seams, and adapters | **DEFER TO PHASE 1** (Selective copy with user approval) |
| [affaan-m/ECC](https://github.com/affaan-m/ECC) | 329,574 | 2026-12-23T12:51:01Z | `88e768f5966094ce7ee163d205ce61c0a566ae31` | `skills/contract-first`, `skills/api-design`, `skills/api-connector-builder` | MIT | **High** (`.antigravity-plugin/`, `SKILL.md` YAML) | `install.sh` runs `npm install`; `.antigravity-plugin/hooks.json` registers a `PreToolUse` Node bridge that can `deny` tool calls; individual skill folders are pure `SKILL.md` | Strong API contract & connector patterns | **DEFER TO PHASE 1** (Selective `SKILL.md` copy only; **never** run `install.sh` or hooks) |
| [anthropics/skills](https://github.com/anthropics/skills) | 212,488 | 2026-12-22T19:50:01Z | `719bc4d770751e89b8937629f83a2f87bcdef070` | `mcp-builder` (only if MCP server added later) | `null` at root (per-skill `Apache-2.0`) | **High** (`spec/agent-skills-spec.md`, `SKILL.md` YAML) | `claude-api` actively blocks edits to non-Anthropic LLM provider files | Low relevance to Phase 0/1 core engine | **DO NOT INSTALL** |
| [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) | 126,872 | 2026-12-23T22:32:00Z | `702dac3bb2282d8c88c003acb15070e21331cd08` | `skills/api-and-interface-design`, `skills/deprecation-and-migration` | MIT | **High** (`.gemini/commands/`, `.agents/`, `SKILL.md` YAML) | `hooks/session-start.sh` uses `jq` (warning says not to wire on native hosts); individual skills are clean Markdown | Directly aligns with Hyrum's Law & expand/contract compatibility | **DEFER TO PHASE 1** (Selective copy with user approval) |
| [github/awesome-copilot](https://github.com/github/awesome-copilot) | 42,452 | 2026-12-25T20:42:20Z | `72b50b3a8e3730d0d4f715cb8202740894414f74` | `skills/protobuf-grpc-api-review`, `skills/openapi-to-application-code`, `skills/security-review` | MIT | **Medium-High** (`skills/<name>/SKILL.md` YAML) | Audited 3 skills are pure Markdown; repo is large community collection (audit per-skill) | Strong schema evolution & security review checklists | **DEFER TO PHASE 1** (Selective copy with user approval) |
| [VoltAgent/awesome-agent-skills](https://github.com/VoltAgent/claude-code-skills) *(redirected)* | 38,604 | 2026-12-21T15:06:08Z | `ce4763dc3ae92b1b6d1afb95ac8fc3d3fcdabdad` | None (curated README index only) | MIT | **N/A** (No `skills/` directory) | Links to 1,800+ external un-audited repos | Discovery index only | **DO NOT INSTALL** |
| [garrytan/gstack](https://github.com/garrytan/gstack) *(Discovered)* | 145,909 | 2026-12-26T18:43:19Z | `1192686f0989d6ea2a55bdc7b47c7329ceb26116` | `guard`, `careful`, `freeze`, `review` | MIT | **Low-Medium** (Claude Code / Codex path-coupled) | `PreToolUse` hooks hardcode `$HOME/.claude/skills/gstack/` + custom `bin/` scripts | Heavy runtime coupling | **DO NOT INSTALL** |
| [microsoft/skills](https://github.com/microsoft/skills) *(Discovered)* | 3,382 | 2026-12-25T11:04:04Z | `a50fc3f32c922763fef923d8ce4623fd5badbf73` | Azure / MS SDK skills | MIT | **Medium** (`.claude-plugin/`) | Official Microsoft repo; Azure-centric | Out of scope for core Rust engine | **DO NOT INSTALL** |
| [rewrite-rs/skills](https://github.com/rewrite-rs/skills) *(Discovered)* | 64 | 2026-11-21T13:33:02Z | `3401e9684565e101c8da6c196f66c01160f77c9a` | `skills/rust/rust-api-design`, `skills/rust/type-driven-design` | BSD-3-Clause | **High** (`SKILL.md` YAML; nested under `skills/rust/`) | Pure Markdown `SKILL.md` files; optional Node validation in `scripts/` | High value for Rust semver & type-driven contracts | **DEFER TO PHASE 1** (Selective copy with user approval) |

---

## 3. Master Orchestrator Decision

- **[RECOMMENDATION]** **Zero external skills installed during Phase 0.** The 16 global skills already present in `/home/tejas/.agents/skills/` are sufficient for Phase 0 research, planning, and specification.
- **[RECOMMENDATION]** For Phase 1 implementation (if approved by the user), selectively copy **only** the pure-Markdown `SKILL.md` files from the 9–11 vetted folders listed in `docs/INSTALLED_SKILLS.md` into `.agents/skills/<skill-name>/SKILL.md`, pinned to the exact commit SHAs above.
