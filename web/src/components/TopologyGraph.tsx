import { useMemo, useRef, useState } from "react";
import {
  LayoutMode,
  SeverityFilter,
  computeConnectedPaths,
  computeTopologyLayout,
  filterTopology,
  findFocusNodeId
} from "../topology/graphEngine";
import { StatusBadge } from "./StatusBadge";

interface TopologyGraphProps {
  nodes: any[];
  edges: any[];
  selectedEp: string;
  diffReport: any | null;
  latestImpact: any | null;
  adapters: any[];
  busy: boolean;
}

type Selection =
  | { type: "node"; item: any }
  | { type: "edge"; item: any }
  | null;

const KIND_SHORT: Record<string, string> = {
  EXTERNAL_ENDPOINT: "EXTERNAL API",
  API_OPERATION: "API OP",
  JSON_FIELD_PATH: "JSON FIELD",
  SERVICE_MODULE: "SERVICE",
  APP_COMPONENT: "APPLICATION",
  ADAPTER_VERSION: "ADAPTER",
  WORKFLOW: "WORKFLOW",
  CONSUMER: "CONSUMER"
};

const KIND_GLYPH: Record<string, string> = {
  EXTERNAL_ENDPOINT: "API",
  API_OPERATION: "OP",
  JSON_FIELD_PATH: "{}",
  SERVICE_MODULE: "SVC",
  APP_COMPONENT: "APP",
  ADAPTER_VERSION: "SHD",
  WORKFLOW: "WF",
  CONSUMER: "USR"
};

export function TopologyGraph({
  nodes,
  edges,
  selectedEp,
  diffReport,
  latestImpact,
  adapters,
  busy
}: TopologyGraphProps) {
  const [selection, setSelection] = useState<Selection>(null);
  const [zoom, setZoom] = useState<number>(1);
  const [pan, setPan] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const [dragging, setDragging] = useState<{ x: number; y: number } | null>(null);
  const [kindFilter, setKindFilter] = useState<string>("ALL");
  const [severityFilter, setSeverityFilter] = useState<SeverityFilter>("ALL");
  const [query, setQuery] = useState<string>("");
  const [layoutMode, setLayoutMode] = useState<LayoutMode>("radial");
  const [pathHighlight, setPathHighlight] = useState<"both" | "downstream" | "upstream">("both");
  const svgRef = useRef<SVGSVGElement | null>(null);

  const impactByNode = useMemo(() => {
    const map = new Map<string, any>();
    if (latestImpact?.findings) {
      for (const f of latestImpact.findings) {
        map.set(f.node_id, f);
      }
    }
    return map;
  }, [latestImpact]);

  const unaffectedSet = useMemo(() => {
    return new Set<string>(latestImpact?.unaffected_node_ids ?? []);
  }, [latestImpact]);

  const { nodes: visibleNodes, edges: visibleEdges, truncatedCount } = useMemo(
    () =>
      filterTopology(nodes, edges, {
        query,
        kindFilter,
        severityFilter,
        impactByNode,
        unaffectedSet
      }),
    [nodes, edges, query, kindFilter, severityFilter, impactByNode, unaffectedSet]
  );

  const activeAdapterByEp = useMemo(() => {
    const map = new Map<string, any>();
    for (const a of adapters) {
      if (a.proposal?.lifecycle_state === "ACTIVE") {
        map.set(a.proposal.spec.endpoint_id, a.proposal);
      }
    }
    return map;
  }, [adapters]);

  const driftedPointers = useMemo(() => {
    const set = new Set<string>();
    if (diffReport?.explanations) {
      for (const ex of diffReport.explanations) {
        const cls = String(ex.classification || "").toUpperCase();
        if (cls !== "NON_BREAKING" && ex.event?.json_pointer) {
          set.add(ex.event.json_pointer);
        }
      }
    }
    return set;
  }, [diffReport]);

  const endpointHasDrift = useMemo(() => {
    if (!diffReport?.verdict?.classification) return false;
    return String(diffReport.verdict.classification).toUpperCase() !== "NON_BREAKING";
  }, [diffReport]);

  const activeFocusNodeId = useMemo(() => {
    if (selection?.type === "node") return selection.item.node_id;
    return findFocusNodeId(visibleNodes, selectedEp, latestImpact);
  }, [selection, visibleNodes, selectedEp, latestImpact]);

  const connectedPaths = useMemo(
    () => computeConnectedPaths(activeFocusNodeId, visibleEdges),
    [activeFocusNodeId, visibleEdges]
  );

  const layout = useMemo(
    () => computeTopologyLayout(visibleNodes, visibleEdges, layoutMode, activeFocusNodeId),
    [visibleNodes, visibleEdges, layoutMode, activeFocusNodeId]
  );

  function getNodeVisual(node: any) {
    const finding = impactByNode.get(node.node_id);
    const isUnaffected = unaffectedSet.has(node.node_id);
    const isEndpointDrift =
      endpointHasDrift &&
      selectedEp &&
      node.endpoint_id === selectedEp &&
      (node.kind === "EXTERNAL_ENDPOINT" || node.kind === "API_OPERATION");
    const hasActiveAdapter =
      (node.endpoint_id && activeAdapterByEp.has(node.endpoint_id)) ||
      Boolean(finding?.protecting_adapter_id);

    let stroke = "var(--border-strong)";
    let badge = "";
    if (finding) {
      const ps = String(finding.protection_status || "").toUpperCase();
      if (ps === "FULLY_PROTECTED") {
        stroke = "var(--status-ok-border)";
        badge = "PROTECTED";
      } else if (ps === "PARTIALLY_PROTECTED") {
        stroke = "var(--status-warn-border)";
        badge = "PARTIAL";
      } else if (ps === "UNPROTECTED") {
        stroke = "var(--status-bad-border)";
        badge = "UNPROTECTED";
      }
    } else if (isEndpointDrift) {
      stroke = "var(--status-bad-border)";
      badge = "DRIFT";
    } else if (isUnaffected) {
      stroke = "var(--border-subtle)";
    }

    return { stroke, badge, finding, hasActiveAdapter };
  }

  function handleFocusAffected() {
    const targetId = findFocusNodeId(visibleNodes, selectedEp, latestImpact);
    if (!targetId) return;
    const node = visibleNodes.find((n) => n.node_id === targetId);
    if (node) {
      setSelection({ type: "node", item: node });
      setZoom(1.05);
      setPan({ x: 0, y: 0 });
    }
  }

  function handleReset() {
    setZoom(1);
    setPan({ x: 0, y: 0 });
    setSelection(null);
    setKindFilter("ALL");
    setSeverityFilter("ALL");
    setQuery("");
    setLayoutMode("radial");
    setPathHighlight("both");
  }

  const selectedFinding =
    selection?.type === "node" ? impactByNode.get(selection.item.node_id) : null;
  const selectionPaths = useMemo(
    () =>
      selection?.type === "node"
        ? computeConnectedPaths(selection.item.node_id, visibleEdges)
        : null,
    [selection, visibleEdges]
  );

  return (
    <div className="panel" data-tour="topology-canvas">
      <div className="panel-header">
        <div>
          <h2 className="panel-title">Interactive Dependency Topology</h2>
          <div className="mono muted" style={{ fontSize: 12, marginTop: 2 }}>
            {visibleNodes.length} node(s) · {visibleEdges.length} edge(s)
            {truncatedCount > 0 && ` (+${truncatedCount} truncated at cap)`}
          </div>
        </div>

        <div className="row">
          <input
            aria-label="Search topology nodes"
            placeholder="Search node ID or name..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            style={{ minWidth: 160 }}
          />
          <select
            aria-label="Filter topology node kind"
            value={kindFilter}
            onChange={(e) => setKindFilter(e.target.value)}
          >
            <option value="ALL">All Kinds</option>
            <option value="EXTERNAL_ENDPOINT">EXTERNAL_ENDPOINT</option>
            <option value="SERVICE_MODULE">SERVICE_MODULE</option>
            <option value="APP_COMPONENT">APP_COMPONENT</option>
            <option value="WORKFLOW">WORKFLOW</option>
            <option value="CONSUMER">CONSUMER</option>
            <option value="ADAPTER_VERSION">ADAPTER_VERSION</option>
          </select>
          <select
            aria-label="Filter by impact severity"
            value={severityFilter}
            onChange={(e) => setSeverityFilter(e.target.value as SeverityFilter)}
          >
            <option value="ALL">All Severities</option>
            <option value="UNPROTECTED">Critical / Unprotected</option>
            <option value="PARTIALLY_PROTECTED">Warning / Partial</option>
            <option value="FULLY_PROTECTED">Protected / Healthy</option>
            <option value="UNAFFECTED">Unaffected</option>
          </select>
          <select
            aria-label="Graph layout mode"
            value={layoutMode}
            onChange={(e) => setLayoutMode(e.target.value as LayoutMode)}
          >
            <option value="layered">Layered Clusters</option>
            <option value="radial">Radial Focus</option>
          </select>
          <button type="button" onClick={handleFocusAffected}>
            Focus Affected
          </button>
          <button
            type="button"
            aria-label="Zoom out topology"
            onClick={() => setZoom((z) => Math.max(0.45, Number((z - 0.15).toFixed(2))))}
          >
            -
          </button>
          <span className="mono muted" style={{ minWidth: 44, textAlign: "center" }}>
            {Math.round(zoom * 100)}%
          </span>
          <button
            type="button"
            aria-label="Zoom in topology"
            onClick={() => setZoom((z) => Math.min(2.2, Number((z + 0.15).toFixed(2))))}
          >
            +
          </button>
          <button
            type="button"
            onClick={() => {
              setZoom(1);
              setPan({ x: 0, y: 0 });
            }}
          >
            Fit
          </button>
          <button type="button" onClick={handleReset}>
            Reset
          </button>
        </div>
      </div>

      {/* Real-Data Impact / Drift Summary */}
      <div className="banner info" style={{ marginBottom: 10 }}>
        {latestImpact ? (
          <span>
            <strong>Impact Summary:</strong> {latestImpact.blast_radius_count} affected downstream
            node(s) · overall score {latestImpact.overall_impact_score}/100 ({latestImpact.overall_tier}
            )
          </span>
        ) : diffReport ? (
          <span>
            <strong>Drift Summary:</strong> {diffReport.summary} (Run Impact Analysis to trace
            affected workflows.)
          </span>
        ) : (
          <span>
            <strong>Topology View:</strong> No affected workflow has been established yet. Run
            Drift Diff &amp; Impact Analysis to highlight blast radius.
          </span>
        )}
      </div>

      {/* Path Highlight & Legend */}
      <div className="row" style={{ justifyContent: "space-between", marginBottom: 10, fontSize: 12 }}>
        <div className="row">
          <span className="badge ok">Protected / Healthy</span>
          <span className="badge warn">Partial / Warning</span>
          <span className="badge bad">Unprotected / Drift</span>
          <span className="badge accent">Selected (#F07836)</span>
        </div>
        <div className="row">
          <span className="muted">Path Focus:</span>
          {(["both", "downstream", "upstream"] as const).map((m) => (
            <button
              key={m}
              type="button"
              className={pathHighlight === m ? "primary" : ""}
              onClick={() => setPathHighlight(m)}
            >
              {m === "both" ? "Both" : m === "downstream" ? "Downstream" : "Upstream"}
            </button>
          ))}
        </div>
      </div>

      {busy && nodes.length === 0 ? (
        <div className="banner">Loading dependency topology from backend...</div>
      ) : nodes.length === 0 ? (
        <div className="banner info">
          No dependency nodes registered yet. Add upstream endpoints and downstream
          services/workflows below to visualize real blast-radius propagation.
        </div>
      ) : visibleNodes.length === 0 ? (
        <div className="banner info">
          No nodes match the current search or filter criteria. Click <strong>Reset</strong> to
          clear filters.
        </div>
      ) : (
        <div className="topology-layout">
          <div className="topology-canvas-wrap">
            <svg
              ref={svgRef}
              className="topology-svg"
              viewBox={`0 0 ${layout.width} ${layout.height}`}
              role="img"
              aria-label="Interactive API dependency topology graph"
              onMouseDown={(e) => {
                if ((e.target as HTMLElement).tagName === "svg") {
                  setDragging({ x: e.clientX - pan.x, y: e.clientY - pan.y });
                }
              }}
              onMouseMove={(e) => {
                if (dragging) {
                  setPan({ x: e.clientX - dragging.x, y: e.clientY - dragging.y });
                }
              }}
              onMouseUp={() => setDragging(null)}
              onMouseLeave={() => setDragging(null)}
            >
              <defs>
                <radialGradient id="topo-atmosphere" cx="50%" cy="50%" r="55%">
                  <stop offset="0%" stopColor="#f07836" stopOpacity="0.14" />
                  <stop offset="45%" stopColor="#1e2433" stopOpacity="0.35" />
                  <stop offset="100%" stopColor="#14171e" stopOpacity="1" />
                </radialGradient>
                <pattern id="topo-grid" width="28" height="28" patternUnits="userSpaceOnUse">
                  <path
                    d="M 28 0 L 0 0 0 28"
                    fill="none"
                    stroke="#252936"
                    strokeWidth="0.7"
                  />
                </pattern>
                <filter id="topo-glow" x="-30%" y="-30%" width="160%" height="160%">
                  <feDropShadow dx="0" dy="0" stdDeviation="5" floodColor="#f07836" floodOpacity="0.55" />
                </filter>
                <filter id="topo-crit-glow" x="-30%" y="-30%" width="160%" height="160%">
                  <feDropShadow dx="0" dy="0" stdDeviation="5" floodColor="#ef4444" floodOpacity="0.55" />
                </filter>
                <marker
                  id="arrow-default"
                  viewBox="0 0 10 10"
                  refX="8"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 1 L 10 5 L 0 9 z" fill="#9ca3af" />
                </marker>
                <marker
                  id="arrow-drift"
                  viewBox="0 0 10 10"
                  refX="8"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 1 L 10 5 L 0 9 z" fill="#ef4444" />
                </marker>
                <marker
                  id="arrow-selected"
                  viewBox="0 0 10 10"
                  refX="8"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 1 L 10 5 L 0 9 z" fill="#f07836" />
                </marker>
              </defs>

              <rect width={layout.width} height={layout.height} fill="url(#topo-atmosphere)" />
              <rect width={layout.width} height={layout.height} fill="url(#topo-grid)" opacity="0.65" />

              <g
                transform={`translate(${pan.x}, ${pan.y}) scale(${zoom})`}
                style={{ transformOrigin: "center" }}
              >
                {layoutMode === "layered" && (
                  <>
                    <text
                      x={56}
                      y={26}
                      fill="#9ca3af"
                      fontSize="11"
                      fontWeight="700"
                      fontFamily="var(--font-mono)"
                    >
                      DOWNSTREAM CONSUMERS
                    </text>
                    <text
                      x={362}
                      y={26}
                      fill="#9ca3af"
                      fontSize="11"
                      fontWeight="700"
                      fontFamily="var(--font-mono)"
                    >
                      SERVICES &amp; COMPONENTS
                    </text>
                    <text
                      x={668}
                      y={26}
                      fill="#9ca3af"
                      fontSize="11"
                      fontWeight="700"
                      fontFamily="var(--font-mono)"
                    >
                      UPSTREAM APIS
                    </text>
                  </>
                )}

                {/* Directed Bezier Edges (Hex-Center to Hex-Center) */}
                {visibleEdges.map((edge) => {
                  const fromPos = layout.positions.get(edge.from_node_id);
                  const toPos = layout.positions.get(edge.to_node_id);
                  if (!fromPos || !toPos) return null;

                  const cx1 = fromPos.x + fromPos.w / 2;
                  const cy1 = fromPos.y + 34;
                  const cx2 = toPos.x + toPos.w / 2;
                  const cy2 = toPos.y + 34;
                  const dx = cx2 - cx1;
                  const dy = cy2 - cy1;
                  const dist = Math.hypot(dx, dy) || 1;
                  const rPad = 36;
                  const x1 = cx1 + (dx / dist) * rPad;
                  const y1 = cy1 + (dy / dist) * rPad;
                  const x2 = cx2 - (dx / dist) * rPad;
                  const y2 = cy2 - (dy / dist) * rPad;

                  // Subtle perpendicular arc so curved Bezier paths look organic
                  const mx = (x1 + x2) / 2;
                  const my = (y1 + y2) / 2;
                  const curveOffset = Math.abs(dy) < 20 ? -26 : 18;
                  const ctrlX = mx - (dy / dist) * curveOffset;
                  const ctrlY = my + (dx / dist) * curveOffset;
                  const d = `M ${x1} ${y1} Q ${ctrlX} ${ctrlY}, ${x2} ${y2}`;
                  const midX = 0.25 * x1 + 0.5 * ctrlX + 0.25 * x2;
                  const midY = 0.25 * y1 + 0.5 * ctrlY + 0.25 * y2;

                  const isSelected =
                    selection?.type === "edge" && selection.item.edge_id === edge.edge_id;
                  const isDriftedEdge =
                    edge.field_pointer && driftedPointers.has(edge.field_pointer);
                  const isDownstream =
                    pathHighlight !== "upstream" && connectedPaths.downstreamEdgeIds.has(edge.edge_id);
                  const isUpstream =
                    pathHighlight !== "downstream" && connectedPaths.upstreamEdgeIds.has(edge.edge_id);

                  const strokeColor = isSelected
                    ? "#f07836"
                    : isDriftedEdge
                    ? "#ef4444"
                    : isDownstream || isUpstream
                    ? "#f07836"
                    : "#6b7280";
                  const marker = isSelected || isDownstream || isUpstream
                    ? "url(#arrow-selected)"
                    : isDriftedEdge
                    ? "url(#arrow-drift)"
                    : "url(#arrow-default)";

                  return (
                    <g
                      key={edge.edge_id}
                      style={{ cursor: "pointer" }}
                      onClick={(ev) => {
                        ev.stopPropagation();
                        setSelection({ type: "edge", item: edge });
                      }}
                    >
                      <path d={d} fill="none" stroke="transparent" strokeWidth={14} />
                      <path
                        d={d}
                        fill="none"
                        stroke={strokeColor}
                        strokeWidth={isSelected || isDriftedEdge || isDownstream || isUpstream ? 2.4 : 1.5}
                        strokeDasharray={isDriftedEdge ? "5 3" : undefined}
                        markerEnd={marker}
                      />
                      <rect
                        x={midX - 54}
                        y={midY - 9}
                        width={108}
                        height={18}
                        rx={3}
                        fill="#18191c"
                        stroke={strokeColor}
                        strokeWidth={0.8}
                      />
                      <text
                        x={midX}
                        y={midY + 3}
                        textAnchor="middle"
                        fill={isSelected ? "#f07836" : "#f4e8dc"}
                        fontSize="9.5"
                        fontFamily="var(--font-mono)"
                      >
                        {(edge.field_pointer || edge.relation).slice(0, 14)} ·{" "}
                        {Number(edge.confidence ?? 1).toFixed(1)}
                      </text>
                    </g>
                  );
                })}

                {/* Hexagonal / Diamond Infrastructure Nodes */}
                {visibleNodes.map((node) => {
                  const pos = layout.positions.get(node.node_id);
                  if (!pos) return null;
                  const isSelected =
                    selection?.type === "node" && selection.item.node_id === node.node_id;
                  const vis = getNodeVisual(node);
                  const isAlert = vis.badge === "UNPROTECTED" || vis.badge === "DRIFT";
                  const borderStroke = isSelected
                    ? "#f07836"
                    : vis.stroke !== "var(--border-strong)"
                    ? vis.stroke
                    : "#475569";
                  const glyph = KIND_GLYPH[node.kind] || "NOD";
                  const cx = pos.w / 2;
                  const cy = 34;

                  return (
                    <g
                      key={node.node_id}
                      transform={`translate(${pos.x}, ${pos.y})`}
                      style={{ cursor: "pointer" }}
                      filter={
                        isSelected
                          ? "url(#topo-glow)"
                          : isAlert
                          ? "url(#topo-crit-glow)"
                          : undefined
                      }
                      role="button"
                      tabIndex={0}
                      aria-label={`Inspect node ${node.node_id}`}
                      onClick={(ev) => {
                        ev.stopPropagation();
                        setSelection({ type: "node", item: node });
                      }}
                      onKeyDown={(ev) => {
                        if (ev.key === "Enter" || ev.key === " ") {
                          ev.preventDefault();
                          setSelection({ type: "node", item: node });
                        }
                      }}
                    >
                      {/* Outer subtle halo ring for alert or selected node */}
                      {(isSelected || isAlert) && (
                        <circle
                          cx={cx}
                          cy={cy}
                          r={37}
                          fill={isAlert ? "rgba(239, 68, 68, 0.08)" : "rgba(240, 120, 54, 0.1)"}
                          stroke={isSelected ? "#f07836" : "#ef4444"}
                          strokeWidth={0.8}
                          strokeDasharray="3 3"
                        />
                      )}

                      {/* Diamond shape for alert/unprotected nodes, Hexagon for normal/protected nodes */}
                      {isAlert ? (
                        <polygon
                          points={`${cx},${cy - 30} ${cx + 32},${cy} ${cx},${cy + 30} ${cx - 32},${cy}`}
                          fill="#251b1e"
                          stroke={borderStroke}
                          strokeWidth={isSelected ? 2.6 : 1.8}
                          strokeLinejoin="round"
                        />
                      ) : (
                        <polygon
                          points={`${cx},${cy - 28} ${cx + 25},${cy - 14} ${cx + 25},${cy + 14} ${cx},${cy + 28} ${cx - 25},${cy + 14} ${cx - 25},${cy - 14}`}
                          fill="#1e2430"
                          stroke={borderStroke}
                          strokeWidth={isSelected ? 2.6 : 1.6}
                          strokeLinejoin="round"
                        />
                      )}

                      {/* Crisp node glyph inside shape */}
                      <text
                        x={cx}
                        y={cy + 4}
                        textAnchor="middle"
                        fill={isAlert ? "#fca5a5" : "#f4e8dc"}
                        fontSize="11.5"
                        fontWeight="800"
                        fontFamily="var(--font-mono)"
                      >
                        {isAlert ? "!" : glyph}
                      </text>

                      {/* Clean label beneath node */}
                      <text
                        x={cx}
                        y={78}
                        textAnchor="middle"
                        fill="#f4e8dc"
                        fontSize="11.5"
                        fontWeight="700"
                        fontFamily="var(--font-sans)"
                      >
                        {String(node.name || node.node_id).slice(0, 20)}
                      </text>
                      <text
                        x={cx}
                        y={93}
                        textAnchor="middle"
                        fill="#9ca3af"
                        fontSize="9.5"
                        fontFamily="var(--font-mono)"
                      >
                        {KIND_SHORT[node.kind] || node.kind} · {node.criticality}
                        {vis.badge ? ` · ${vis.badge}` : ""}
                      </text>

                      {vis.hasActiveAdapter && (
                        <g transform={`translate(${cx + 18}, ${cy - 26})`}>
                          <circle r={7} fill="#22c55e" stroke="#18191c" strokeWidth={1.5} />
                          <text
                            y={3}
                            textAnchor="middle"
                            fill="#18191c"
                            fontSize="8.5"
                            fontWeight="800"
                            fontFamily="var(--font-mono)"
                          >
                            ✓
                          </text>
                        </g>
                      )}
                    </g>
                  );
                })}
              </g>
            </svg>
          </div>

          {/* Detail Inspector Panel */}
          <aside className="topology-inspector" aria-label="Graph selection inspector">
            <div className="panel-header" style={{ marginBottom: 10 }}>
              <h3 className="panel-title">Inspector</h3>
              {selection && (
                <button type="button" onClick={() => setSelection(null)}>
                  Clear
                </button>
              )}
            </div>

            {!selection ? (
              <p className="mono muted" style={{ fontSize: 12 }}>
                Select any node or directed edge in the topology canvas to inspect provenance,
                upstream/downstream paths, impact score, and active adapter status.
              </p>
            ) : selection.type === "node" ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 8, fontSize: 12 }}>
                <div>
                  <div className="muted">Node ID</div>
                  <div className="mono">{selection.item.node_id}</div>
                </div>
                <div>
                  <div className="muted">Display Name</div>
                  <div style={{ fontWeight: 600 }}>{selection.item.name}</div>
                </div>
                <div className="row">
                  <span className="badge info">{selection.item.kind}</span>
                  <span className="badge">{selection.item.criticality}</span>
                </div>
                <div>
                  <div className="muted">Linked Endpoint</div>
                  <div className="mono">{selection.item.endpoint_id ?? "None"}</div>
                </div>
                {selectionPaths && (
                  <div className="mono muted">
                    Upstream deps: {selectionPaths.upstreamNodeIds.size} · Downstream consumers:{" "}
                    {selectionPaths.downstreamNodeIds.size}
                  </div>
                )}

                {selectedFinding ? (
                  <div
                    style={{
                      borderTop: "1px solid var(--border-subtle)",
                      paddingTop: 8,
                      marginTop: 4,
                      display: "flex",
                      flexDirection: "column",
                      gap: 6
                    }}
                  >
                    <div className="muted">Impact Propagation</div>
                    <StatusBadge status={selectedFinding.protection_status} />
                    <div className="mono">
                      Score: {selectedFinding.raw_impact_score} -&gt;{" "}
                      {selectedFinding.residual_impact_score}
                    </div>
                    <div className="mono">
                      Hop Distance: {selectedFinding.hop_distance} (
                      {selectedFinding.is_direct ? "Direct" : "Transitive"})
                    </div>
                    {selectedFinding.protecting_adapter_id && (
                      <div className="mono">
                        Adapter: {selectedFinding.protecting_adapter_id}
                      </div>
                    )}
                    <div className="muted">{selectedFinding.rationale}</div>
                  </div>
                ) : (
                  <div className="mono muted" style={{ marginTop: 4 }}>
                    {unaffectedSet.has(selection.item.node_id)
                      ? "Status: UNAFFECTED in latest impact run."
                      : "No affected workflow established for this node."}
                  </div>
                )}
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 8, fontSize: 12 }}>
                <div>
                  <div className="muted">Edge ID</div>
                  <div className="mono">{selection.item.edge_id}</div>
                </div>
                <div>
                  <div className="muted">Direction</div>
                  <div className="mono">
                    {selection.item.from_node_id} -&gt; {selection.item.to_node_id}
                  </div>
                </div>
                <div>
                  <div className="muted">Relation &amp; Field Pointer</div>
                  <div className="mono">
                    {selection.item.relation} ({selection.item.field_pointer ?? "*"})
                  </div>
                </div>
                <div>
                  <div className="muted">Evidence Provenance</div>
                  <div className="mono">
                    {selection.item.evidence_kind} (confidence {selection.item.confidence})
                  </div>
                  {selection.item.evidence_ref && (
                    <div className="mono muted">ref: {selection.item.evidence_ref}</div>
                  )}
                </div>
                {selection.item.first_observed_ms && (
                  <div>
                    <div className="muted">First Observed</div>
                    <div className="mono">
                      {new Date(selection.item.first_observed_ms).toISOString()}
                    </div>
                  </div>
                )}
              </div>
            )}
          </aside>
        </div>
      )}
    </div>
  );
}
