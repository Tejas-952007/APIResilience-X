# Gamma-Ready Complete Prompt

Create an 11-slide technical hackathon presentation for **APIResilience-X** (HackWave 3.0 — Problem Statement 3: *The Internet After the API*). Use a crisp white content canvas (`#FFFFFF`) with dark navy (`#0F172A`) title and closing slides, no decorative glows, and exact verified technical facts only:

1. **Title:** APIResilience-X — Adaptive Rust runtime for detecting undocumented API changes, mapping downstream blast radius, and recovering safely with human-approved pure-data adapters. Repo: `https://github.com/Tejas-952007/APIResilience-X`.
2. **Problem:** Undocumented upstream API changes (renames like `name -> display_name`, deleted required fields, int-to-dollar shifts, `429`/`503` failures) silently break downstream apps while static OpenAPI specs stay outdated.
3. **Working Prototype:** Live Graphite + Burnt Orange Control Plane (`:8080`) featuring 6 Headline KPIs, Risk-to-Recovery Journey, Observation Latency & 429 Status Graphs, and Blast-Radius Risk Score Trend.
4. **Architecture:** Six-crate acyclic Rust monolith (`arx-core`, `arx-probe`, `arx-drift`, `arx-adapter`, `arx-store`, `arx-cli`) with `unsafe_code = "forbid"`, SSRF/DNS guard, depth-64 JSON cap, SQLite WAL (`V1-V8`), and hash-chained JSONL outbox.
5. **Live Recovery Trace:** 6 gated stages for `name -> display_name`: Observe & Fingerprint → Detect `SOFT_BREAKING` (`0.95`) → Map Blast Radius (`2` workflows) → Synthesize `RenameField` + SHA-256 → Consumer Schema Regression + Human Approval → Activate (`2 -> 0` blast radius).
6. **Topology & Wizard:** Interactive SVG Dependency Topology Map, 6-Stage Beginner-Friendly Recovery Wizard, and 7-Mission Guided Academy.
7. **Verified Results:** `9/9` `demo_e2e.sh` stages, `8/8` simulator scenarios classified, `5/5` unsafe repairs rejected, `12/12` frontend tests, `47` audit entries, blast radius `55 -> 0`.
8. **Differentiation & Honest Limits:** Compare vs Static OpenAPI Linters, API Gateways, and LLM Code-Gen; state honest current limits (on-demand polling, public HTTPS/local HTTP without Bearer secret-ref UI yet).
9. **Ecosystem:** One Rust binary serving Web Console (`:8080`), 8-tab Ratatui TUI, 13-command CLI, 3 Simulators (`:9101-9103`), Audit Outbox, and Public HTTPS APIs.
10. **Foundations:** Hyrum's Law, Expand & Contract Migrations, RFC 6901 JSON Pointer, JSON Schema Draft 2020-12.
11. **Live Demo & QR:** GitHub `https://github.com/Tejas-952007/APIResilience-X`, `demo/apiresilience-x-demo.mp4`, `./scripts/demo_e2e.sh`, and QR code.
