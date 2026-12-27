# Speaker Notes (5–6 Minute Judge Pitch) — APIResilience-X

- **Slide 1 (0:00–0:25):** Introduce APIResilience-X for HackWave 3.0 PS3 (*The Internet After the API*). State the core promise: detect undocumented API drift, map downstream blast radius, and recover compatibility safely using human-approved pure-data adapters.
- **Slide 2 (0:25–1:00):** Explain the pain: upstream teams rename fields, change types/scales, or hit 429/503s without updating OpenAPI specs. Downstream services break silently.
- **Slide 3 (1:00–1:40):** Show the live Graphite + Burnt Orange Control Plane: 6 Headline KPIs, Risk-to-Recovery Journey, and real Latency / HTTP 429 failure graphs.
- **Slide 4 (1:40–2:20):** Walk through the 6-crate acyclic Rust monolith (`unsafe_code = "forbid"`): `arx-probe` (SSRF + depth 64), `arx-drift` (fingerprint + impact), `arx-adapter` (pure-data `TransformOp` + SHA-256), `arx-store` (SQLite WAL + hash-chained audit outbox).
- **Slide 5 (2:20–3:05):** Trace `name -> display_name` end-to-end: Observe → Fingerprint → Drift Diff (`SOFT_BREAKING`, `0.95`) → Impact (`59/100`, `2` unprotected workflows) → Synthesize & Validate → Regression → Human Approval → Activate (`0` blast radius).
- **Slide 6 (3:05–3:40):** Highlight the interactive Dependency Topology Map and 6-Stage Guided Recovery Wizard that explain every check in plain English.
- **Slide 7 (3:40–4:15):** Present verified test evidence: `9/9` E2E demo stages, `8/8` scenarios classified, `5/5` unsafe repairs rejected, `12/12` frontend tests, `47` audit entries.
- **Slide 8 (4:15–4:45):** Contrast against static linters, manual gateways, and unsafe LLM code-gen; honestly note current scope (on-demand polling, public HTTPS / local HTTP without auth secret-ref UI yet).
- **Slide 9 (4:45–5:10):** Show the multi-surface ecosystem: Web Console, 8-tab Ratatui TUI, 13-command CLI, 3 simulators.
- **Slide 10 (5:10–5:30):** Briefly cite engineering foundations (Hyrum's Law, Expand/Contract, RFC 6901).
- **Slide 11 (5:30–5:50):** Point judges to the GitHub QR code, `demo/apiresilience-x-demo.mp4`, and `./scripts/demo_e2e.sh`. Open for Q&A.
