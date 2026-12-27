# APIResilience-X — Topology Graph Redesign Audit

**Date:** 2026-12-27  
**Audited Files:** `web/src/components/TopologyGraph.tsx`, `web/src/views/TopologyView.tsx`, `web/src/styles.css`.

---

## 1. Current Implementation Gaps

1. **No Search or Severity Filtering:**
   - Only `kindFilter` exists; operators cannot search nodes by ID/name or filter by `UNPROTECTED` / `PARTIALLY_PROTECTED` / `FULLY_PROTECTED` severity.
2. **No Upstream/Downstream Path Focus:**
   - Clicking a node inspects its metadata, but does not highlight its upstream dependencies or downstream blast-radius paths across the SVG edges.
3. **No Radial Focus Layout or Cluster Framing:**
   - Only a flat 3-column layout exists; there is no option to center a changed/selected dependency in a radial view or visually frame logical service clusters.
4. **Minimal Edge Metadata & Visual Depth:**
   - Edges do not show confidence or distinguish downstream impacted paths from unaffected edges, and the SVG canvas lacks a subtle infrastructure grid or restrained selection/drift glow.
5. **No Dedicated Unit Tests for Graph Engine Edge Cases:**
   - 0 nodes, 1 node, disconnected components, cycles, large graphs, missing evidence, and active adapter protection have no frontend unit tests.

---

## 2. Redesign Architecture

1. Extract `web/src/topology/graphEngine.ts` (pure, deterministic TypeScript):
   - `filterTopology(...)`: search, kind, and severity filtering.
   - `computeConnectedPaths(...)`: cycle-safe BFS for upstream and downstream node/edge sets.
   - `computeTopologyLayout(...)`: deterministic `layered` (with cluster frames) and `radial` (centered on focus node) layouts with zero overlap.
2. Upgrade `web/src/components/TopologyGraph.tsx` with search, severity filter, layout switcher, `Focus Affected` button, `Upstream`/`Downstream` path highlighting, subtle SVG grid + restrained glow, distinct node glyphs, confidence-annotated Bezier edges, and enhanced Inspector.
3. Add `web/tests/topology.test.mjs` covering all 10 required graph scenarios.
