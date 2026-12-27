# APIResilience-X — Research & Agent Skills Audit Report

**Audit Date:** 2026-12-26  
**Auditor:** Agent A — Research & Skill Auditor  
**Workspace:** `/home/tejas/APIResilience-X`  
**Scope:** Evaluation of 7 target GitHub Agent Skills repositories plus 3 discovered high-signal repositories for relevance to **APIResilience-X** (autonomous API drift detection, semantic compatibility assessment, safe adapter generation/recovery, and verification).

> **Quality Control Legend:** Every major technical claim in this report is tagged with one of:  
> `VERIFIED FACT` | `TESTED RESULT` | `RECOMMENDATION` | `ASSUMPTION` | `UNKNOWN` | `BLOCKER`

---

## 1. Baseline: Already-Installed Global Skills

`VERIFIED FACT`: Listing `/home/tejas/.agents/skills` returned 16 installed skill directories:
1. `brainstorming`
2. `dashboard-design`
3. `diagnosing-superpowers`
4. `dispatching-parallel-agents`
5. `executing-plans`
6. `finishing-a-development-branch`
7. `receiving-code-review`
8. `requesting-code-review`
9. `subagent-driven-development`
10. `systematic-debugging`
11. `test-driven-development`
12. `using-git-worktrees`
13. `using-superpowers`
14. `verification-before-completion`
15. `writing-plans`
16. `writing-skills`

`VERIFIED FACT`: 15 of the 16 globally installed skills in `/home/tejas/.agents/skills/` match the exact 15 skill folders in `obra/superpowers` (`skills/`). Only `dashboard-design` is external to `obra/superpowers`.

`RECOMMENDATION`: **Zero duplication policy.** Do not install any repository or skill that duplicates these 16 workflow/process skills (especially TDD, debugging, planning, git worktrees, and code review workflows) unless it adds distinct API-contract, schema-evolution, security, or Rust/systems-engineering value.

---

## 2. Summary Evaluation Table

| Repository | Stars | Last Pushed (UTC) | Latest Commit SHA | License | Relevant Skills | Compatibility (Agent Skills / Antigravity) | Security Findings | Recommendation | Phase 0 Installation Decision |
| :--- | ---: | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| [obra/superpowers](https://github.com/obra/superpowers) | 344,060 | 2026-12-25T21:18:50Z | `522986dabe61` | MIT | All 15 workflow skills | **High** (`.antigravity-plugin/`, `GEMINI.md`, `SKILL.md` YAML) | Shell `hooks/session-start` reads local `SKILL.md`; clean | **Already installed** (15/16 global skills) | **DO NOT INSTALL** (Duplicate) |
| [mattpocock/skills](https://github.com/mattpocock/skills) | 357,964 | 2026-12-23T14:30:54Z | `688f28b1fffc` | MIT | `domain-modeling`, `codebase-design`, `improve-codebase-architecture` | **Medium-High** (`SKILL.md` YAML; nested under `skills/engineering/`) | `agents/` subdirs + `/setup-matt-pocock-skills` slash cmd; no malicious scripts | High value for DDD/seams/adapters | **SELECTIVE COPY ONLY** (`domain-modeling`, `codebase-design`) |
| [affaan-m/ECC](https://github.com/affaan-m/ECC) | 329,574 | 2026-12-23T12:51:01Z | `88e768f59660` | MIT | `contract-first`, `api-design`, `api-connector-builder`, `rust-patterns`, `rust-testing`, `security-review` | **High** (`.antigravity-plugin/`, `hooks/antigravity-hooks.json`, `SKILL.md` YAML) | `install.sh` runs `npm install --ignore-scripts`; `PreToolUse` hook runs Node runtime bridge (`deny` on failure) | Strong API contract & Rust patterns; heavy harness if installed whole | **SELECTIVE COPY ONLY** (`contract-first`, `api-design`, `api-connector-builder`) — **DO NOT** run `install.sh` or hook bridge |
| [anthropics/skills](https://github.com/anthropics/skills) | 212,488 | 2026-12-22T19:50:01Z | `719bc4d77075` | `null` at root (per-skill `Apache-2.0` `LICENSE.txt`) | `mcp-builder`, `webapp-testing` | **High** (`spec/agent-skills-spec.md`, `SKILL.md` YAML) | `claude-api` enforces Anthropic SDK & greps repo; no malicious scripts | `mcp-builder` useful only if exposing MCP server | **DO NOT INSTALL IN PHASE 0** |
| [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) | 126,872 | 2026-12-23T22:32:00Z | `702dac3bb228` | MIT | `api-and-interface-design`, `deprecation-and-migration`, `security-and-hardening` | **High** (`.gemini/commands/`, `.agents/`, `SKILL.md` YAML) | `hooks/session-start.sh` requires `jq` & injects meta-skill; individual skills are pure Markdown | Excellent Hyrum's Law & expand/contract migration guidance | **SELECTIVE COPY ONLY** (`api-and-interface-design`, `deprecation-and-migration`) |
| [github/awesome-copilot](https://github.com/github/awesome-copilot) | 42,452 | 2026-12-25T20:42:20Z | `72b50b3a8e37` | MIT | `protobuf-grpc-api-review`, `openapi-to-application-code`, `security-review`, `typespec-api-operations` | **Medium-High** (`skills/<name>/SKILL.md` YAML; Copilot-oriented ecosystem) | Pure Markdown in audited `SKILL.md` files; huge community repo (audit per-skill) | Strong wire/schema evolution & security review prompts | **SELECTIVE COPY ONLY** (`protobuf-grpc-api-review`, `openapi-to-application-code`, `security-review`) |
| [VoltAgent/awesome-agent-skills](https://github.com/VoltAgent/claude-code-skills) *(redirected)* | 38,604 | 2026-12-21T15:06:08Z | `ce4763dc3ae9` | MIT | None directly (curated index/README of 1,800+ links) | **N/A** (Directory/index repo, no `skills/` folder) | Links to external third-party repos; requires auditing each target | Useful as a discovery index only | **DO NOT INSTALL** (Index only) |
| [garrytan/gstack](https://github.com/garrytan/gstack) *(Discovered)* | 145,909 | 2026-12-26T18:43:19Z | `1192686f0989` | MIT | `guard`, `careful`, `freeze`, `review`, `test-audit` | **Low-Medium** (Claude Code / Codex oriented; `PreToolUse` hooks hardcode `$HOME/.claude/skills/gstack/...`) | Heavy local runtime (`bin/`, `browse/`, `setup`, `PreToolUse` shell hooks) | Overkill & path-coupled to Claude Code | **DO NOT INSTALL IN PHASE 0** |
| [microsoft/skills](https://github.com/microsoft/skills) *(Discovered)* | 3,382 | 2026-12-25T11:04:04Z | `a50fc3f32c92` | MIT | Azure/MS SDK grounding skills (`deep-wiki`, etc.) | **Medium** (`.claude-plugin/marketplace.json`, `.github/plugins/`) | Official Microsoft repo; Azure-centric scope | Low relevance unless targeting Azure SDKs | **DO NOT INSTALL IN PHASE 0** |
| [rewrite-rs/skills](https://github.com/rewrite-rs/skills) *(Discovered)* | 64 | 2026-11-21T13:33:02Z | `3401e9684565` | BSD-3-Clause | `rust-api-design`, `type-driven-design`, `rust-errors`, `rust-observability` | **High** (`SKILL.md` YAML; nested under `skills/rust/<name>/`) | Pure Markdown skills; Node validation scripts in `scripts/` | Exceptional Rust semver/breaking-change & type-driven guidance | **SELECTIVE COPY ONLY** (if Rust is chosen for core engine) |

---

## 3. Detailed Per-Repository Audits

### 3.1 `obra/superpowers`
- **Metadata (`VERIFIED FACT`):** `https://github.com/obra/superpowers` | Stars: `344,060` | Default branch: `main` | Last pushed: `2026-12-25T21:18:50Z` | Latest commit: `522986dabe61efd8bee711a6ffe30df679cf6195` (`Release v7.1.0`) | License: `MIT`.
- **Structure & Compatibility (`VERIFIED FACT`):** Contains `.antigravity-plugin/plugin.json`, `gemini-extension.json`, `GEMINI.md`, `AGENTS.md`, `hooks/`, `scripts/`, and `skills/` with 15 skill directories. Fully compliant with Agent Skills standard and Google Antigravity.
- **Security Audit (`VERIFIED FACT`):** `hooks/session-start` is a POSIX shell script that reads `skills/using-superpowers/SKILL.md` using shell builtins (`read -r -d ''`) to avoid subshell forks; no network calls or remote code execution.
- **Relevance & Decision (`VERIFIED FACT` / `RECOMMENDATION`):** All 15 skills are **already installed** in `/home/tejas/.agents/skills/`. **Do NOT install.**

### 3.2 `mattpocock/skills`
- **Metadata (`VERIFIED FACT`):** `https://github.com/mattpocock/skills` | Stars: `357,964` | Default branch: `main` | Last pushed: `2026-12-23T14:30:54Z` | Latest commit: `688f28b1fffc493a91d0d92f4a41ec1a8a853194` | License: `MIT`.
- **Structure & Compatibility (`VERIFIED FACT`):** Skills are nested by category (`skills/engineering/`, `skills/productivity/`, `skills/misc/`, `skills/in-progress/`, `skills/deprecated/`). Individual `SKILL.md` files use standard YAML frontmatter (`name`, `description`).
- **Relevant Skills (`VERIFIED FACT`):**
  - `skills/engineering/domain-modeling`: Guides `GLOSSARY.md`, bounded contexts, and `docs/adr/` architecture decision records. Directly useful for defining APIResilience-X's domain vocabulary (drift, semantic compatibility, adapter, seam).
  - `skills/engineering/codebase-design`: Defines deep modules, seams, adapters, and interface leverage.
  - `skills/engineering/tdd` & `code-review`: Overlap with already-installed `test-driven-development` and `requesting-code-review`. Furthermore, `code-review` references `/setup-matt-pocock-skills` (Claude-specific setup).
- **Security & Portability (`VERIFIED FACT`):** `scripts/` contains `check-frontmatter.mjs`, `link-skills.sh`, `list-skills.sh`, `sync-plugin-version.mjs`. Skill folders contain `agents/` subdirectories for subagent prompts. Pure Markdown `SKILL.md` files are safe to copy; avoid `code-review` due to `/setup-matt-pocock-skills` coupling.
- **Decision (`RECOMMENDATION`):** Selective copy of `domain-modeling` and `codebase-design` only if needed; flatten to `.agents/skills/<skill-name>/SKILL.md`.

### 3.3 `affaan-m/ECC` (Everything Claude Code)
- **Metadata (`VERIFIED FACT`):** `https://github.com/affaan-m/ECC` | Stars: `329,574` | Default branch: `main` | Last pushed: `2026-12-23T12:51:01Z` | Latest commit: `88e768f5966094ce7ee163d205ce61c0a566ae31` | License: `MIT`.
- **Structure & Compatibility (`VERIFIED FACT`):** Massive multi-harness repo with `.antigravity-plugin/plugin.json`, `.antigravity-plugin/hooks.json`, `hooks/antigravity-hooks.json`, `install.sh`, and 100+ skills in `skills/`. Individual skills use YAML frontmatter (`name`, `description`, `metadata.origin`).
- **Relevant Skills (`VERIFIED FACT`):**
  - `skills/contract-first/SKILL.md`: Governs OpenAPI, AsyncAPI, Protocol Buffers, and JSON Schema contracts to prevent field drift and mock/production shape mismatches. **Directly aligned with APIResilience-X.**
  - `skills/api-design/SKILL.md`: REST resource naming, status codes, pagination, error shapes, versioning.
  - `skills/api-connector-builder/SKILL.md`: Pattern-matched API connector/adapter generation with registry wiring and error handling.
  - `skills/rust-patterns/SKILL.md` & `skills/rust-testing/SKILL.md`: Relevant if Rust is used.
- **Security Audit (`VERIFIED FACT`):**
  - `install.sh` runs `npm install --ignore-scripts --no-audit --no-fund` and invokes `scripts/install-apply.js`.
  - `.antigravity-plugin/hooks.json` registers a `PreToolUse` hook on `run_command|write_file|edit_file|...` that executes an inline `node -e` script loading `scripts/antigravity/hook-bridge.js` from `~/.gemini/config/plugins/ecc` (or similar paths) and **denies tool calls** (`decision: 'deny'`) if it cannot bind the external runtime.
  - By contrast, the individual skill folders (`contract-first`, `api-design`, `api-connector-builder`) contain **only `SKILL.md`** with zero scripts.
- **Decision (`RECOMMENDATION`):** **Do NOT run `install.sh` or install the ECC Antigravity plugin/hooks** (unnecessary `PreToolUse` gatekeeping and Node runtime coupling). If desired, **selectively copy only** `skills/contract-first`, `skills/api-design`, and `skills/api-connector-builder`.

### 3.4 `anthropics/skills`
- **Metadata (`VERIFIED FACT`):** `https://github.com/anthropics/skills` | Stars: `212,488` | Default branch: `main` | Last pushed: `2026-12-22T19:50:01Z` | Latest commit: `719bc4d770751e89b8937629f83a2f87bcdef070` | License: GitHub API reports `null` at repo root; inspected `skills/mcp-builder/LICENSE.txt` and `skills/docx/LICENSE.txt` are `Apache-2.0`, while `THIRD_PARTY_NOTICES.md` lists BSD-2-Clause notices (`imageio`, `imageio-ffmpeg`).
- **Structure & Compatibility (`VERIFIED FACT`):** Defines `spec/agent-skills-spec.md`. Skills reside in `skills/<name>/SKILL.md` with YAML frontmatter.
- **Relevant Skills (`VERIFIED FACT`):** `mcp-builder` (building MCP servers in Python/TypeScript), `webapp-testing`, `claude-api`.
- **Security & Behavioral Audit (`VERIFIED FACT`):** `claude-api/SKILL.md` instructs the agent to grep the codebase for competing LLM providers (`openai`, `google.generativeai`, `genai`, etc.) and refuse to edit non-Anthropic files with Anthropic SDK calls. This is undesirable in a Google Antigravity / multi-provider environment.
- **Decision (`RECOMMENDATION`):** **Do NOT install in Phase 0.** Only reference `mcp-builder` if APIResilience-X later exposes an MCP server.

### 3.5 `addyosmani/agent-skills`
- **Metadata (`VERIFIED FACT`):** `https://github.com/addyosmani/agent-skills` | Stars: `126,872` | Default branch: `main` | Last pushed: `2026-12-23T22:32:00Z` | Latest commit: `702dac3bb2282d8c88c003acb15070e21331cd08` | License: `MIT`.
- **Structure & Compatibility (`VERIFIED FACT`):** Includes `.gemini/commands/`, `.agents/`, `hooks/`, `scripts/`, and 22 skills in `skills/`. Standard `SKILL.md` YAML frontmatter.
- **Relevant Skills (`VERIFIED FACT`):**
  - `skills/api-and-interface-design/SKILL.md`: Covers Hyrum's Law, the One-Version Rule, and observable behavior contracts. **Highly relevant to APIResilience-X's semantic compatibility assessment.**
  - `skills/deprecation-and-migration/SKILL.md`: Covers expand/contract migrations, zero-downtime schema/API changes, and safe sunsetting. **Highly relevant to safe adapter generation/recovery.**
  - `skills/security-and-hardening/SKILL.md`: Security hardening practices.
  - Overlap: `test-driven-development` and `using-agent-skills` overlap with installed `obra/superpowers` skills.
- **Security Audit (`VERIFIED FACT`):** `hooks/session-start.sh` requires `jq` and injects `using-agent-skills/SKILL.md` into `SessionStart`; its own header warns not to wire it on hosts that already route skills natively. Individual `SKILL.md` files are clean Markdown.
- **Decision (`RECOMMENDATION`):** **Selective copy only** of `api-and-interface-design` and `deprecation-and-migration`; do not install `hooks/session-start.sh` or duplicate `test-driven-development`.

### 3.6 `github/awesome-copilot`
- **Metadata (`VERIFIED FACT`):** `https://github.com/github/awesome-copilot` | Stars: `42,452` | Default branch: `main` | Last pushed: `2026-12-25T20:42:20Z` | Latest commit: `72b50b3a8e3730d0d4f715cb8202740894414f74` | License: `MIT`.
- **Structure & Compatibility (`VERIFIED FACT`):** Large community repository (`skills/`, `agents/`, `instructions/`, `plugins/`, `mcp.json`). Individual skills in `skills/<name>/SKILL.md` use standard YAML frontmatter (`name`, `description`).
- **Relevant Skills (`VERIFIED FACT`):**
  - `skills/protobuf-grpc-api-review/SKILL.md`: Explicitly audits old vs. new `.proto`/gRPC schemas for wire and ProtoJSON compatibility, mixed-version rollouts, and breaking changes. **Directly applicable to APIResilience-X.**
  - `skills/openapi-to-application-code/SKILL.md`: Analyzes OpenAPI specs for endpoints, schemas, and auth schemes.
  - `skills/security-review/SKILL.md`: Data-flow security review across JS/TS, Python, Go, Rust, etc.
  - `skills/typespec-api-operations/SKILL.md`: TypeSpec REST operation patterns (M365-oriented).
- **Security Audit (`VERIFIED FACT` / `ASSUMPTION`):** The three audited skills (`protobuf-grpc-api-review`, `openapi-to-application-code`, `security-review`) are pure Markdown instructions. Because this is a large community-contributed repository, any additional skill copied from it must be individually audited before adoption (`ASSUMPTION`: other uninspected folders may contain scripts or Copilot-specific slash commands).
- **Decision (`RECOMMENDATION`):** **Selective copy only** of `protobuf-grpc-api-review`, `openapi-to-application-code`, and `security-review`.

### 3.7 `VoltAgent/awesome-agent-skills` (Redirected to `VoltAgent/claude-code-skills`)
- **Metadata (`VERIFIED FACT`):** `https://github.com/VoltAgent/awesome-agent-skills` redirects via GitHub API to `VoltAgent/claude-code-skills` | Stars: `38,604` | Default branch: `main` | Last pushed: `2026-12-21T15:06:08Z` | Latest commit: `ce4763dc3ae92b1b6d1afb95ac8fc3d3fcdabdad` | License: `MIT`.
- **Structure & Compatibility (`VERIFIED FACT`):** Root contains only `.gitignore`, `CONTRIBUTING.md`, `LICENSE`, `README.md`, `assets/`. There is **no `skills/` directory** and **no `SKILL.md` files**—it is a curated Awesome-list README linking to 1,800+ external skills.
- **Security & Decision (`VERIFIED FACT` / `RECOMMENDATION`):** Cannot be installed as a skill pack; external links require per-repo auditing. **Do NOT install.**

---

## 4. Discovered Additional Repositories (High-Signal Candidates)

### 4.1 `garrytan/gstack`
- **Metadata (`VERIFIED FACT`):** `https://github.com/garrytan/gstack` | Stars: `145,909` | Default branch: `main` | Last pushed: `2026-12-26T18:43:19Z` | Latest commit: `1192686f0989d6ea2a55bdc7b47c7329ceb26116` | License: `MIT`.
- **Audit (`VERIFIED FACT`):** Provides `guard`, `careful`, `freeze`, `review`, `test-audit`, and browser QA tools. However, `guard/SKILL.md` hardcodes `PreToolUse` hooks pointing to `$HOME/.claude/skills/gstack/careful/bin/check-careful.sh` and `freeze/bin/check-freeze.sh`, and ships custom `bin/`, `browse/`, and `setup` scripts.
- **Decision (`RECOMMENDATION`):** **Do NOT install in Phase 0.** Path-coupled to Claude Code (`~/.claude/skills/gstack/`) and introduces heavy local binary/hook dependencies.

### 4.2 `microsoft/skills`
- **Metadata (`VERIFIED FACT`):** `https://github.com/microsoft/skills` | Stars: `3,382` | Default branch: `main` | Last pushed: `2026-12-25T11:04:04Z` | Latest commit: `a50fc3f32c922763fef923d8ce4623fd5badbf73` | License: `MIT`.
- **Audit (`VERIFIED FACT`):** Official Microsoft SDK/Azure/AI Foundry grounding skills organized under `.github/plugins/` and `.claude-plugin/marketplace.json`.
- **Decision (`RECOMMENDATION`):** **Do NOT install in Phase 0.** Too Azure/Microsoft-SDK-specific for APIResilience-X's core scope.

### 4.3 `rewrite-rs/skills`
- **Metadata (`VERIFIED FACT`):** `https://github.com/rewrite-rs/skills` | Stars: `64` | Default branch: `main` | Last pushed: `2026-11-21T13:33:02Z` | Latest commit: `3401e9684565e101c8da6c196f66c01160f77c9a` | License: `BSD-3-Clause`.
- **Audit (`VERIFIED FACT`):** Contains `skills/rust/` (`rust-api-design`, `type-driven-design`, `rust-errors`, `rust-observability`, `async-rust`, `idiomatic-rust`, `ownership-not-clone`, `rust-concurrency`, `rust-performance`, `unsafe-rust`) and `skills/porting/`. `rust-api-design/SKILL.md` specifically addresses crate public surfaces, trait design, and **which changes break semver**.
- **Decision (`RECOMMENDATION`):** **Selective copy only** (`rust-api-design`, `type-driven-design`) *if and only if* APIResilience-X's core engine or adapter runtime is implemented in Rust.

---

## 5. Phase 0 Action Plan & Exact Skill Recommendations

1. **Keep Phase 0 Lean (`RECOMMENDATION`):** Do **not** clone or bulk-install any external skill repository, and do **not** run any `install.sh` or `setup` scripts. Your existing `/home/tejas/.agents/skills/` (16 skills) already covers planning, brainstorming, TDD, debugging, subagent execution, git worktrees, and verification.
2. **Exact Cherry-Picked Skill Folders (Optional, Requires User Approval) (`RECOMMENDATION`):**
   If you want domain-specific skills for APIResilience-X without bloat, copy **only** the `SKILL.md` (and pure-Markdown reference docs) of these exact folders into `.agents/skills/<skill-name>/`:
   - **API Contracts & Drift:**
     - `affaan-m/ECC` → `skills/contract-first`
     - `affaan-m/ECC` → `skills/api-design`
     - `affaan-m/ECC` → `skills/api-connector-builder`
     - `github/awesome-copilot` → `skills/protobuf-grpc-api-review`
     - `github/awesome-copilot` → `skills/openapi-to-application-code`
   - **Compatibility & Safe Migration:**
     - `addyosmani/agent-skills` → `skills/api-and-interface-design`
     - `addyosmani/agent-skills` → `skills/deprecation-and-migration`
   - **Domain & Seam Architecture:**
     - `mattpocock/skills` → `skills/engineering/domain-modeling` *(flatten to `.agents/skills/domain-modeling/`)*
     - `mattpocock/skills` → `skills/engineering/codebase-design` *(flatten to `.agents/skills/codebase-design/`)*
   - **Security:**
     - `github/awesome-copilot` → `skills/security-review`
   - **Rust (Conditional on Stack Choice):**
     - `rewrite-rs/skills` → `skills/rust/rust-api-design` *(flatten to `.agents/skills/rust-api-design/`)*
     - `rewrite-rs/skills` → `skills/rust/type-driven-design` *(flatten to `.agents/skills/type-driven-design/`)*
3. **Why Others Are Excluded in Phase 0 (`VERIFIED FACT` / `RECOMMENDATION`):**
   - `obra/superpowers`: 100% duplicated by `/home/tejas/.agents/skills/`.
   - `affaan-m/ECC` (full plugin) & `garrytan/gstack`: Introduce `PreToolUse` shell/Node hooks that gate or block tool execution and couple to specific plugin paths.
   - `anthropics/skills`: `claude-api` actively blocks non-Anthropic provider edits; remaining skills are largely document/media generation (`docx`, `pdf`, `pptx`, `xlsx`) irrelevant to APIResilience-X.
   - `VoltAgent/claude-code-skills`: Index README only; no installable skills.
   - `microsoft/skills`: Azure/Microsoft SDK focus outside core scope.
