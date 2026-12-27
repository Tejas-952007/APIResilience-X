# APIResilience-X — Reader Experience Audit

**Date:** 2026-12-27  
**Audited Target:** `documentation/` (VitePress `1.6.4`, 21 Markdown pages, `vitepress-plugin-mermaid`)

---

## 1. Current Reader Experience Gaps

1. **No Reading Modes (`Quick Read` / `Guided Read` / `Deep Dive` / `Focus Mode`):**
   - Every chapter presents all introductory concepts, formulas, edge cases, and source references at the same visual weight simultaneously. Busy readers or beginners cannot skim a chapter in 60 seconds without wading through deep implementation details.
2. **No Progressive Disclosure:**
   - Dense technical walkthroughs, mathematical gates (binomial sparse-absence, Shannon entropy, Jaro-Winkler thresholds), and failure edge cases are rendered inline as flat paragraphs or tables instead of collapsible `<details>` blocks.
3. **No Reading Progress, Reading Time, or Section Tracking:**
   - Readers have no scroll progress bar, estimated reading time, current heading indicator, or remembered scroll position when returning to a long chapter.
4. **No Beginner-Friendly "Explain Simply" Interaction:**
   - Technical concepts (SSRF DNS rebinding, pure-data `TransformOp` ASTs, transactional outbox idempotency) lack an inline, locally authored plain-English toggle for non-specialists.
5. **Wall-of-Text Risk in Technical Sections:**
   - Several chapters open directly with dense lists or architecture tables instead of conversational Q&A headings, short 2–3 sentence paragraphs, `What you will learn` framing, and selective semantic highlighting (`Key takeaway`, `Security boundary`, `Common mistake`).

---

## 2. Reader-First Design Plan

1. **Custom VitePress Theme (`documentation/.vitepress/theme/`):**
   - `Layout.vue` wrapping `DefaultTheme.Layout` with `#doc-before` injecting `ReaderBar.vue`.
   - `ReaderBar.vue`: Reading progress bar, estimated reading time, active section indicator, 4-mode switcher (`Quick Read`, `Guided Read`, `Deep Dive`, `Focus Mode`), keyboard shortcuts (`Alt+1/2/3/F`), and remembered scroll-position resume.
   - `ExplainSimply.vue`: Locally authored plain-English toggle (`Explain Simply` / `Show Technical`) with analogy, one-sentence summary, and why it matters (zero external AI calls).
   - `custom.css`: Graphite + Burnt Orange selective highlighting, Focus Mode chrome hiding, and Quick/Guided/Deep mode visibility rules.
2. **Chapter Structure Upgrade:**
   - Refactor key chapters into conversational, ChatGPT-like scannable sections with `What you will learn`, `One-sentence explanation`, `Why this matters`, `Simple real-world example`, `Key takeaway`, `<ExplainSimply>` toggles, and `<details class="arx-deep-dive">` progressive disclosure.
