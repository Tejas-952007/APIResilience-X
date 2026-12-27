import { useState } from "react";
import { apiJson } from "../api";
import { TopologyGraph } from "../components/TopologyGraph";
import { Endpoint, RunActionFn } from "../types";

interface TopologyViewProps {
  deps: { nodes: any[]; edges: any[] };
  endpoints: Endpoint[];
  selectedEp: string;
  diffReport: any | null;
  impactRuns: any[];
  adapters: any[];
  busy: boolean;
  runAction: RunActionFn;
}

export function TopologyView({
  deps,
  endpoints,
  selectedEp,
  diffReport,
  impactRuns,
  adapters,
  busy,
  runAction
}: TopologyViewProps) {
  const [nodeId, setNodeId] = useState<string>("");
  const [nodeKind, setNodeKind] = useState<string>("APP_COMPONENT");
  const [nodeName, setNodeName] = useState<string>("");
  const [nodeCrit, setNodeCrit] = useState<string>("P1");
  const [nodeEpId, setNodeEpId] = useState<string>("");
  const [edgeId, setEdgeId] = useState<string>("");
  const [edgeFrom, setEdgeFrom] = useState<string>("");
  const [edgeTo, setEdgeTo] = useState<string>("");
  const [edgeRel, setEdgeRel] = useState<string>("READS_FIELD");
  const [edgePtr, setEdgePtr] = useState<string>("");
  const [edgeEv, setEdgeEv] = useState<string>("EXPLICIT_REGISTRATION");
  const [edgeEvRef, setEdgeEvRef] = useState<string>("");
  const [edgeConf, setEdgeConf] = useState<string>("1.0");
  const [depError, setDepError] = useState<string | null>(null);

  async function handleRegisterNode(e: React.FormEvent) {
    e.preventDefault();
    setDepError(null);
    const id = nodeId.trim();
    const nm = nodeName.trim();
    if (!id || !/^[A-Za-z0-9._-]+$/.test(id)) {
      setDepError("Node ID is required (letters, numbers, '-', '_', '.').");
      return;
    }
    if (!nm) {
      setDepError("Node Name is required.");
      return;
    }
    await runAction("Register Dependency Node", async () => {
      try {
        await apiJson("/api/dependencies/nodes", {
          method: "POST",
          body: JSON.stringify({
            node_id: id,
            kind: nodeKind,
            name: nm,
            criticality: nodeCrit,
            endpoint_id: nodeEpId || null
          })
        });
        setNodeId("");
        setNodeName("");
      } catch (err: any) {
        setDepError(err.message);
        throw err;
      }
    });
  }

  async function handleRegisterEdge(e: React.FormEvent) {
    e.preventDefault();
    setDepError(null);
    const id = edgeId.trim();
    const ptr = edgePtr.trim();
    const conf = Number(edgeConf);
    if (!id || !/^[A-Za-z0-9._-]+$/.test(id)) {
      setDepError("Edge ID is required (letters, numbers, '-', '_', '.').");
      return;
    }
    if (!edgeFrom || !edgeTo) {
      setDepError("Both source and target nodes are required.");
      return;
    }
    if (edgeFrom === edgeTo) {
      setDepError("Self-loop edges are not permitted.");
      return;
    }
    if (ptr && (!ptr.startsWith("/") || /\s/.test(ptr))) {
      setDepError("Field Pointer must start with '/' and contain no whitespace.");
      return;
    }
    if (!Number.isFinite(conf) || conf < 0 || conf > 1) {
      setDepError("Confidence must be a number between 0.0 and 1.0.");
      return;
    }
    await runAction("Register Dependency Edge", async () => {
      try {
        await apiJson("/api/dependencies/edges", {
          method: "POST",
          body: JSON.stringify({
            edge_id: id,
            from_node_id: edgeFrom,
            to_node_id: edgeTo,
            relation: edgeRel,
            field_pointer: ptr || null,
            evidence_kind: edgeEv,
            evidence_ref: edgeEvRef.trim() || null,
            confidence: conf
          })
        });
        setEdgeId("");
        setEdgePtr("");
        setEdgeEvRef("");
      } catch (err: any) {
        setDepError(err.message);
        throw err;
      }
    });
  }

  const latestImpact =
    impactRuns.find((r) => !selectedEp || r.endpoint_id === selectedEp) ?? impactRuns[0] ?? null;

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">Dependency Topology</h1>
          <p className="page-subtitle">
            Interactive dependency graph, drift/impact propagation, and field-level edge provenance.
          </p>
        </div>
      </div>

      <TopologyGraph
        nodes={deps.nodes}
        edges={deps.edges}
        selectedEp={selectedEp}
        diffReport={diffReport}
        latestImpact={latestImpact}
        adapters={adapters}
        busy={busy}
      />

      <div className="panel">
        <div className="panel-header">
          <h2 className="panel-title">Manage Dependency Graph (Nodes &amp; Edges)</h2>
        </div>
        {depError && <div className="banner err">{depError}</div>}
        <form onSubmit={handleRegisterNode} style={{ marginBottom: 14 }}>
          <div className="row">
            <input
              aria-label="Node ID"
              placeholder="Node ID (e.g. crm-sync)"
              value={nodeId}
              onChange={(e) => setNodeId(e.target.value)}
            />
            <select
              aria-label="Node Kind"
              value={nodeKind}
              onChange={(e) => setNodeKind(e.target.value)}
            >
              <option value="EXTERNAL_ENDPOINT">EXTERNAL_ENDPOINT</option>
              <option value="APP_COMPONENT">APP_COMPONENT</option>
              <option value="SERVICE_MODULE">SERVICE_MODULE</option>
              <option value="WORKFLOW">WORKFLOW</option>
              <option value="CONSUMER">CONSUMER</option>
              <option value="API_OPERATION">API_OPERATION</option>
              <option value="JSON_FIELD_PATH">JSON_FIELD_PATH</option>
              <option value="ADAPTER_VERSION">ADAPTER_VERSION</option>
            </select>
            <input
              aria-label="Node Name"
              placeholder="Display Name"
              value={nodeName}
              onChange={(e) => setNodeName(e.target.value)}
            />
            <select
              aria-label="Criticality"
              value={nodeCrit}
              onChange={(e) => setNodeCrit(e.target.value)}
            >
              <option value="P0">P0</option>
              <option value="P1">P1</option>
              <option value="P2">P2</option>
              <option value="P3">P3</option>
            </select>
            <select
              aria-label="Linked Endpoint"
              value={nodeEpId}
              onChange={(e) => setNodeEpId(e.target.value)}
            >
              <option value="">No linked endpoint</option>
              {endpoints.map((ep) => (
                <option key={ep.endpoint_id} value={ep.endpoint_id}>
                  {ep.endpoint_id}
                </option>
              ))}
            </select>
            <button className="primary" type="submit" disabled={busy}>
              Add Node
            </button>
          </div>
        </form>

        <form onSubmit={handleRegisterEdge}>
          <div className="row">
            <input
              aria-label="Edge ID"
              placeholder="Edge ID (e.g. e-crm)"
              value={edgeId}
              onChange={(e) => setEdgeId(e.target.value)}
            />
            <select
              aria-label="From Node"
              value={edgeFrom}
              onChange={(e) => setEdgeFrom(e.target.value)}
            >
              <option value="">From Node...</option>
              {deps.nodes.map((n) => (
                <option key={n.node_id} value={n.node_id}>
                  {n.node_id}
                </option>
              ))}
            </select>
            <select
              aria-label="To Node"
              value={edgeTo}
              onChange={(e) => setEdgeTo(e.target.value)}
            >
              <option value="">To Node...</option>
              {deps.nodes.map((n) => (
                <option key={n.node_id} value={n.node_id}>
                  {n.node_id}
                </option>
              ))}
            </select>
            <select
              aria-label="Relation"
              value={edgeRel}
              onChange={(e) => setEdgeRel(e.target.value)}
            >
              <option value="READS_FIELD">READS_FIELD</option>
              <option value="WRITES_FIELD">WRITES_FIELD</option>
              <option value="CONSUMES">CONSUMES</option>
              <option value="DEPENDS_ON">DEPENDS_ON</option>
              <option value="CALLS">CALLS</option>
              <option value="TRANSFORMS">TRANSFORMS</option>
              <option value="PROTECTED_BY_ADAPTER">PROTECTED_BY_ADAPTER</option>
            </select>
            <input
              aria-label="Field Pointer"
              placeholder="Pointer (e.g. /name)"
              value={edgePtr}
              onChange={(e) => setEdgePtr(e.target.value)}
            />
            <select
              aria-label="Evidence Kind"
              value={edgeEv}
              onChange={(e) => setEdgeEv(e.target.value)}
            >
              <option value="EXPLICIT_REGISTRATION">EXPLICIT_REGISTRATION</option>
              <option value="MANUAL_DECLARATION">MANUAL_DECLARATION</option>
              <option value="CONSUMER_CONTRACT">CONSUMER_CONTRACT</option>
              <option value="TEST_FIXTURE">TEST_FIXTURE</option>
              <option value="OBSERVED_RUNTIME_ACCESS">OBSERVED_RUNTIME_ACCESS</option>
              <option value="ADAPTER_TRANSFORMATION">ADAPTER_TRANSFORMATION</option>
            </select>
            <input
              aria-label="Evidence Ref"
              placeholder="Evidence Ref (optional)"
              value={edgeEvRef}
              onChange={(e) => setEdgeEvRef(e.target.value)}
            />
            <input
              aria-label="Confidence"
              style={{ width: 72 }}
              value={edgeConf}
              onChange={(e) => setEdgeConf(e.target.value)}
            />
            <button className="primary" type="submit" disabled={busy || deps.nodes.length < 2}>
              Add Edge
            </button>
          </div>
        </form>
      </div>

      <div className="grid-2">
        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">Dependency Graph Nodes ({deps.nodes.length})</h2>
          </div>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Node ID</th>
                  <th>Kind</th>
                  <th>Criticality</th>
                  <th>Endpoint</th>
                </tr>
              </thead>
              <tbody>
                {deps.nodes.length === 0 ? (
                  <tr>
                    <td colSpan={4} className="mono muted">
                      No dependency nodes registered yet.
                    </td>
                  </tr>
                ) : (
                  deps.nodes.map((n) => (
                    <tr key={n.node_id}>
                      <td className="mono">{n.node_id}</td>
                      <td className="mono">{n.kind}</td>
                      <td className="mono">{n.criticality}</td>
                      <td className="mono">{n.endpoint_id ?? "-"}</td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>

        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">Dependency Graph Edges ({deps.edges.length})</h2>
          </div>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>From -&gt; To</th>
                  <th>Relation</th>
                  <th>Pointer</th>
                  <th>Evidence</th>
                </tr>
              </thead>
              <tbody>
                {deps.edges.length === 0 ? (
                  <tr>
                    <td colSpan={4} className="mono muted">
                      No dependency edges registered yet. Add at least two nodes above first.
                    </td>
                  </tr>
                ) : (
                  deps.edges.map((e) => (
                    <tr key={e.edge_id}>
                      <td className="mono">
                        {e.from_node_id} -&gt; {e.to_node_id}
                      </td>
                      <td className="mono">{e.relation}</td>
                      <td className="mono">{e.field_pointer ?? "*"}</td>
                      <td className="mono">
                        {e.evidence_kind} ({e.confidence})
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </>
  );
}
