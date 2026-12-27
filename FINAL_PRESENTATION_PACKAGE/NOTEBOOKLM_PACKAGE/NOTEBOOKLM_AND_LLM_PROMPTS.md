# Prompts for Google NotebookLM, Google Gemini & ChatGPT

## 1. Google NotebookLM — Slide Deck / Briefing Prompt
*(Upload the 4 `.md` files in `NOTEBOOKLM_PACKAGE/` first, then paste this into NotebookLM Chat or Slide Deck Customize)*

> Using ONLY the uploaded APIResilience-X source documents, generate a 12-slide HackWave 3.0 Final Demo presentation structure. Cover: (1) Title & Core Promise, (2) Problem Statement & Market Impact (why static OpenAPI specs fail), (3) Proposed Solution & 5 Core Technical Innovations, (4) Six-Crate Acyclic Rust Architecture (`unsafe_code = forbid`), (5) Methodology (ShapeTrie fingerprinting, Jaro-Winkler rename matching, blast-radius graph, pure-data TransformOp AST), (6) Live Prototype & 429/Latency Telemetry, (7) Verified E2E Results (`9/9` demo stages, `8/8` scenarios, `5/5` unsafe rejections, blast radius `2 -> 0`), (8) Competitive Differentiation, (9) Multi-Surface Ecosystem (Web, TUI, CLI, Simulators), (10) Honest Limitations & Future Scope (auto-polling daemon, secret-refs, inline proxy, gRPC/GraphQL), (11) Research References (Hyrum's Law, Parallel Change, RFC 6901, JSON Schema 2020-12, OWASP SSRF), (12) Live Demo & GitHub QR. Keep each slide under 95 words with crisp bullets and zero fabricated numbers.

---

## 2. Google Gemini / ChatGPT — Technical Slide & Speaker Script Prompt

> Act as a Principal Systems Architect pitching **APIResilience-X** at HackWave 3.0 (PS3: The Internet After the API). Write concise, judge-ready slide copy and 30-second speaker notes per slide for 12 slides. Rules:
> - Enforce strict truthfulness: use ONLY verified Rust crate names (`arx-core`, `arx-probe`, `arx-drift`, `arx-adapter`, `arx-store`, `arx-cli`) and verified test metrics (`9/9` `demo_e2e.sh`, `8/8` scenarios, `5/5` unsafe repairs rejected, `12/12` web tests, `47` audit entries, blast radius `2 -> 0`).
> - Never invent SLA uptime percentages or dollar loss metrics.
> - Explicitly include Market Impact, Methodology, Honest Limitations (on-demand polling, no Bearer secret-ref UI yet), Future Scope, and clickable References.
> - Keep every slide's on-screen text scannable in 5 seconds (max 3–5 bullets, <= 12 words per bullet).
