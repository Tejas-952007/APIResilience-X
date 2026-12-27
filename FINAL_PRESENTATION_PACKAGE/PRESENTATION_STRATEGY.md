# Presentation Strategy — APIResilience-X (HackWave 3.0 PS3)

## 1. Competition Context & Stage
- **Event:** HackWave 3.0 — Problem Statement 3 (*The Internet After the API*)
- **Round / Format:** Final Working Prototype & Technical Demo Presentation
- **Recommended Slide Count:** **11 Slides** (optimal 5–7 minute judge pitch + Q&A buffer)
- **Primary Judging Criteria Addressed:**
  1. Problem-statement alignment (detecting, understanding, and recovering from undocumented API changes)
  2. Technical depth & security rigor (Rust `unsafe_code = "forbid"`, SSRF defense, SHA-256 pure-data AST, fail-closed gates)
  3. Explainability & blast-radius intelligence (persistent dependency graph + immutable snapshots)
  4. Real working multi-surface demo (Web UI + CLI + Ratatui TUI + 3 local HTTP simulators + recorded demo video)

## 2. Recommended Slide Sequence
1. **Title & Value Proposition** (`title`)
2. **The Problem: Silent Upstream Drift** (`problem_hook`)
3. **Working Prototype: Control Plane & Live 429/Latency Graphs** (`device_showcase`)
4. **Six-Crate Acyclic Rust Architecture** (`architecture`)
5. **Live Recovery Trace: `name` → `display_name` in 6 Gated Stages** (`workflow_trace`)
6. **Dependency Topology & Guided Recovery Wizard** (`device_showcase`)
7. **Verified E2E & Safety Gates** (`chart`)
8. **Competitive Differentiation & Honest Limitations** (`table`)
9. **Multi-Surface Ecosystem (Web, CLI, TUI, Simulators, SQLite Outbox)** (`ecosystem_map`)
10. **Engineering & Research Foundations** (`literature_review` — placed near the END)
11. **Live Demo, Video & GitHub QR** (`demo_closing`)

## 3. Visual Identity & Exclusions
- **Deck Visual System:** Crisp `#FFFFFF` content canvas with solid `#0F172A` Midnight Navy Title/Closing sandwich (`midnight-executive` preset) for maximum projector legibility, paired with real Graphite (`#18191C`) + Burnt Orange (`#F07836`) product screenshots.
- **Anti-AI-Slop Rules:** Zero title underlines, zero radial glows, zero fake metrics (`99.99% uptime`), zero fabricated benchmarks, zero repeated identical card grids.
- **What Is Excluded:** Low-level SQL migration DDL dumps, unverified SLA claims, and internal phase-audit checklists (kept in `docs/`).
