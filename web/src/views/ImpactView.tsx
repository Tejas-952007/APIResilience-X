import { useState } from "react";
import { apiJson } from "../api";
import { StatusBadge } from "../components/StatusBadge";
import { RunActionFn } from "../types";

interface ImpactViewProps {
  selectedEp: string;
  impactRuns: any[];
  busy: boolean;
  runAction: RunActionFn;
}

export function ImpactView({ selectedEp, impactRuns, busy, runAction }: ImpactViewProps) {
  const [reproducedRun, setReproducedRun] = useState<any | null>(null);
  const latestImpact =
    impactRuns.find((r) => !selectedEp || r.endpoint_id === selectedEp) ?? impactRuns[0] ?? null;
  const affectedNodes: any[] = Array.isArray(latestImpact?.affected_nodes)
    ? latestImpact.affected_nodes
    : [];
  const protectedCount = affectedNodes.filter(
    (n) => String(n.protection_status || "").toUpperCase() === "FULLY_PROTECTED"
  ).length;

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">Impact Analysis</h1>
          <p className="page-subtitle">
            Propagate detected drift across the dependency graph and reproduce historical runs.
          </p>
        </div>
        <button
          type="button"
          className="primary"
          data-tour="analyze-impact"
          disabled={busy || !selectedEp}
          onClick={() =>
            runAction("Impact Analysis", async () => {
              await apiJson("/api/impact/analyze", {
                method: "POST",
                body: JSON.stringify({ endpoint_id: selectedEp, limit: 1 })
              });
            })
          }
        >
          Analyze Dependency Impact
        </button>
      </div>

      <section className="kpi-strip" aria-label="Impact Analysis KPIs">
        <div className="kpi">
          <div className="kpi-label">Blast Radius</div>
          <div className="kpi-val">
            {latestImpact ? latestImpact.blast_radius_count : "N/A"}
          </div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Impact Score (Rule-Based)</div>
          <div className="kpi-val">
            {latestImpact ? `${latestImpact.overall_impact_score}/100` : "N/A"}
          </div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Severity Tier</div>
          <div className="kpi-val" style={{ fontSize: 18 }}>
            {latestImpact ? latestImpact.overall_tier : "N/A"}
          </div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Adapter-Protected Nodes</div>
          <div className="kpi-val">
            {latestImpact ? `${protectedCount}/${affectedNodes.length}` : "N/A"}
          </div>
        </div>
      </section>

      <div className="panel">
        <div className="panel-header">
          <h2 className="panel-title">Latest Blast-Radius Assessment</h2>
        </div>

        {!latestImpact ? (
          <p className="mono muted">
            No impact runs recorded yet. Click &apos;Analyze Dependency Impact&apos; above.
          </p>
        ) : (
          <div>
            <div className="row" style={{ marginBottom: 12 }}>
              <span className="mono">Run: {latestImpact.run_id}</span>
              <StatusBadge status={latestImpact.overall_tier} />
              <span className="mono">
                score={latestImpact.overall_impact_score}/100 | blast_radius=
                {latestImpact.blast_radius_count}
              </span>
            </div>
            <div className="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>Node</th>
                    <th>Hop</th>
                    <th>Protection</th>
                    <th>Raw -&gt; Residual</th>
                    <th>Rationale</th>
                  </tr>
                </thead>
                <tbody>
                  {latestImpact.findings.map((f: any) => (
                    <tr key={f.node_id}>
                      <td className="mono">
                        {f.node_id} ({f.node_kind})
                      </td>
                      <td className="mono">
                        {f.is_direct ? "Direct (1)" : `Transitive (${f.hop_distance})`}
                      </td>
                      <td>
                        <StatusBadge status={f.protection_status} />
                      </td>
                      <td className="mono">
                        {f.raw_impact_score} -&gt; {f.residual_impact_score}
                      </td>
                      <td>{f.rationale}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <p className="mono muted" style={{ marginTop: 10 }}>
              Unaffected nodes: {latestImpact.unaffected_node_ids.join(", ") || "none"}
            </p>
          </div>
        )}
      </div>

      <div className="panel">
        <div className="panel-header">
          <h2 className="panel-title">Historical Impact Runs ({impactRuns.length})</h2>
        </div>
        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Run ID</th>
                <th>Endpoint</th>
                <th>Score</th>
                <th>Blast</th>
                <th>Reproduce</th>
              </tr>
            </thead>
            <tbody>
              {impactRuns.length === 0 ? (
                <tr>
                  <td colSpan={5} className="mono muted">
                    No historical impact runs stored.
                  </td>
                </tr>
              ) : (
                impactRuns.map((r) => (
                  <tr key={r.run_id}>
                    <td className="mono">{r.run_id}</td>
                    <td className="mono">{r.endpoint_id}</td>
                    <td className="mono">
                      {r.overall_impact_score} ({r.overall_tier})
                    </td>
                    <td className="mono">{r.blast_radius_count}</td>
                    <td>
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() =>
                          runAction("Reproduce Snapshot", async () => {
                            const rep = await apiJson("/api/impact/reproduce", {
                              method: "POST",
                              body: JSON.stringify({ run_id: r.run_id })
                            });
                            setReproducedRun(rep);
                          })
                        }
                      >
                        Reproduce
                      </button>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
        {reproducedRun && (
          <div style={{ marginTop: 12 }}>
            <div className="banner info">
              <span className="badge info" style={{ marginRight: 8 }}>
                HISTORICAL SNAPSHOT REPRODUCTION
              </span>
              <span className="mono">
                run={reproducedRun.run_id} | analyzed_at=
                {new Date(reproducedRun.analyzed_at_ms).toISOString()} | live_graph=UNCHANGED
              </span>
            </div>
            <pre>{JSON.stringify(reproducedRun, null, 2)}</pre>
          </div>
        )}
      </div>
    </>
  );
}
