export type LayoutMode = "layered" | "radial";
export type SeverityFilter =
  | "ALL"
  | "UNPROTECTED"
  | "PARTIALLY_PROTECTED"
  | "FULLY_PROTECTED"
  | "UNAFFECTED";

export const MAX_RENDERED_NODES = 160;

export const LAYER_ORDER: Record<string, number> = {
  CONSUMER: 0,
  WORKFLOW: 0,
  APP_COMPONENT: 1,
  SERVICE_MODULE: 1,
  ADAPTER_VERSION: 1,
  JSON_FIELD_PATH: 2,
  API_OPERATION: 2,
  EXTERNAL_ENDPOINT: 2
};

export interface NodePosition {
  x: number;
  y: number;
  w: number;
  h: number;
  layer: number;
}

export interface TopologyLayoutResult {
  positions: Map<string, NodePosition>;
  width: number;
  height: number;
  truncatedCount: number;
}

export interface ConnectedPaths {
  upstreamNodeIds: Set<string>;
  downstreamNodeIds: Set<string>;
  upstreamEdgeIds: Set<string>;
  downstreamEdgeIds: Set<string>;
}

/**
 * Filter nodes and edges deterministically by search query, node kind, and impact severity.
 */
export function filterTopology(
  nodes: any[],
  edges: any[],
  opts: {
    query: string;
    kindFilter: string;
    severityFilter: SeverityFilter;
    impactByNode: Map<string, any>;
    unaffectedSet: Set<string>;
  }
): { nodes: any[]; edges: any[]; truncatedCount: number } {
  const q = opts.query.trim().toLowerCase();
  const filtered = nodes.filter((n) => {
    if (opts.kindFilter !== "ALL" && n.kind !== opts.kindFilter) {
      return false;
    }
    if (q) {
      const hay = `${n.node_id || ""} ${n.name || ""} ${n.endpoint_id || ""}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    if (opts.severityFilter !== "ALL") {
      const finding = opts.impactByNode.get(n.node_id);
      const ps = String(finding?.protection_status || "").toUpperCase();
      if (opts.severityFilter === "UNAFFECTED") {
        if (finding && !opts.unaffectedSet.has(n.node_id)) return false;
      } else if (ps !== opts.severityFilter) {
        return false;
      }
    }
    return true;
  });

  const truncatedCount = Math.max(0, filtered.length - MAX_RENDERED_NODES);
  const visibleNodes = filtered.slice(0, MAX_RENDERED_NODES);
  const ids = new Set(visibleNodes.map((n) => n.node_id));
  const visibleEdges = edges.filter(
    (e) => ids.has(e.from_node_id) && ids.has(e.to_node_id)
  );
  return { nodes: visibleNodes, edges: visibleEdges, truncatedCount };
}

/**
 * Cycle-safe BFS to compute upstream dependencies (outgoing from -> to)
 * and downstream consumers (incoming to <- from) relative to `focusNodeId`.
 */
export function computeConnectedPaths(
  focusNodeId: string | null,
  edges: any[]
): ConnectedPaths {
  const upstreamNodeIds = new Set<string>();
  const downstreamNodeIds = new Set<string>();
  const upstreamEdgeIds = new Set<string>();
  const downstreamEdgeIds = new Set<string>();

  if (!focusNodeId) {
    return { upstreamNodeIds, downstreamNodeIds, upstreamEdgeIds, downstreamEdgeIds };
  }

  // Upstream: follow from_node_id -> to_node_id (what focusNodeId depends on)
  const upQueue: string[] = [focusNodeId];
  const upVisited = new Set<string>([focusNodeId]);
  while (upQueue.length > 0) {
    const cur = upQueue.shift()!;
    for (const e of edges) {
      if (e.from_node_id === cur) {
        upstreamEdgeIds.add(e.edge_id);
        if (!upVisited.has(e.to_node_id)) {
          upVisited.add(e.to_node_id);
          upstreamNodeIds.add(e.to_node_id);
          upQueue.push(e.to_node_id);
        }
      }
    }
  }

  // Downstream: follow to_node_id -> from_node_id (who depends on focusNodeId)
  const downQueue: string[] = [focusNodeId];
  const downVisited = new Set<string>([focusNodeId]);
  while (downQueue.length > 0) {
    const cur = downQueue.shift()!;
    for (const e of edges) {
      if (e.to_node_id === cur) {
        downstreamEdgeIds.add(e.edge_id);
        if (!downVisited.has(e.from_node_id)) {
          downVisited.add(e.from_node_id);
          downstreamNodeIds.add(e.from_node_id);
          downQueue.push(e.from_node_id);
        }
      }
    }
  }

  return { upstreamNodeIds, downstreamNodeIds, upstreamEdgeIds, downstreamEdgeIds };
}

/**
 * Pick the most relevant focus node from real drift/impact/endpoint state.
 */
export function findFocusNodeId(
  nodes: any[],
  selectedEp: string,
  latestImpact: any | null
): string | null {
  if (latestImpact?.findings?.length > 0) {
    const sorted = [...latestImpact.findings].sort(
      (a, b) => (b.residual_impact_score ?? 0) - (a.residual_impact_score ?? 0)
    );
    const match = nodes.find((n) => n.node_id === sorted[0].node_id);
    if (match) return match.node_id;
  }
  if (selectedEp) {
    const epNode = nodes.find((n) => n.endpoint_id === selectedEp);
    if (epNode) return epNode.node_id;
  }
  return nodes[0]?.node_id ?? null;
}

/**
 * Deterministic, overlap-free layout in either Layered Cluster or Radial Focus mode.
 */
export function computeTopologyLayout(
  visibleNodes: any[],
  edges: any[],
  mode: LayoutMode,
  focusNodeId: string | null
): TopologyLayoutResult {
  const nodeW = 148;
  const nodeH = 104;
  const positions = new Map<string, NodePosition>();

  if (visibleNodes.length === 0) {
    return { positions, width: 960, height: 420, truncatedCount: 0 };
  }

  if (mode === "radial" && focusNodeId && visibleNodes.some((n) => n.node_id === focusNodeId)) {
    const paths = computeConnectedPaths(focusNodeId, edges);
    const centerNode = visibleNodes.find((n) => n.node_id === focusNodeId)!;
    const ring1: any[] = [];
    const ring2: any[] = [];

    for (const n of visibleNodes) {
      if (n.node_id === focusNodeId) continue;
      if (paths.downstreamNodeIds.has(n.node_id) || paths.upstreamNodeIds.has(n.node_id)) {
        ring1.push(n);
      } else {
        ring2.push(n);
      }
    }
    ring1.sort((a, b) => String(a.node_id).localeCompare(String(b.node_id)));
    ring2.sort((a, b) => String(a.node_id).localeCompare(String(b.node_id)));

    const r1 = Math.max(195, ring1.length * 48);
    const r2 = ring2.length > 0 ? r1 + Math.max(180, ring2.length * 40) : r1;
    const padX = 150;
    const padY = 120;
    const width = Math.max(920, r2 * 2 + padX * 2);
    const height = Math.max(480, (ring2.length > 0 || ring1.length > 2 ? r2 * 2 : r1 * 1.4) + padY * 2);
    const cx = width / 2;
    const cy = height / 2;

    positions.set(centerNode.node_id, {
      x: cx - nodeW / 2,
      y: cy - nodeH / 2,
      w: nodeW,
      h: nodeH,
      layer: 0
    });

    ring1.forEach((n, idx) => {
      // For 1 connected neighbor, place cleanly to the right/left; for >=2, distribute radially
      const angle =
        ring1.length === 1
          ? 0
          : (2 * Math.PI * idx) / ring1.length - Math.PI / 2;
      positions.set(n.node_id, {
        x: cx + r1 * Math.cos(angle) - nodeW / 2,
        y: cy + r1 * Math.sin(angle) - nodeH / 2,
        w: nodeW,
        h: nodeH,
        layer: 1
      });
    });

    ring2.forEach((n, idx) => {
      const angle = (2 * Math.PI * idx) / Math.max(1, ring2.length) - Math.PI / 4;
      positions.set(n.node_id, {
        x: cx + r2 * Math.cos(angle) - nodeW / 2,
        y: cy + r2 * Math.sin(angle) - nodeH / 2,
        w: nodeW,
        h: nodeH,
        layer: 2
      });
    });

    return { positions, width, height, truncatedCount: 0 };
  }

  // Deterministic 3-layer cluster layout
  const buckets: any[][] = [[], [], []];
  for (const n of visibleNodes) {
    const col = LAYER_ORDER[n.kind] ?? 1;
    buckets[col].push(n);
  }
  for (const b of buckets) {
    b.sort((a, c) => String(a.node_id).localeCompare(String(c.node_id)));
  }

  const colX = [86, 406, 726];
  const rowGap = 44;
  const padY = 64;
  const maxRows = Math.max(1, ...buckets.map((b) => b.length));
  const width = 960;
  const height = Math.max(420, padY * 2 + maxRows * (nodeH + rowGap) - rowGap);

  buckets.forEach((colNodes, colIdx) => {
    const totalH = colNodes.length > 0 ? colNodes.length * (nodeH + rowGap) - rowGap : 0;
    const startY = Math.max(padY, (height - totalH) / 2);
    colNodes.forEach((n, rowIdx) => {
      positions.set(n.node_id, {
        x: colX[colIdx],
        y: startY + rowIdx * (nodeH + rowGap),
        w: nodeW,
        h: nodeH,
        layer: colIdx
      });
    });
  });

  return { positions, width, height, truncatedCount: 0 };
}
