import { apiJson } from "../api";
import { StatusBadge } from "../components/StatusBadge";
import { RunActionFn } from "../types";

interface DriftViewProps {
  selectedEp: string;
  observations: any[];
  diffReport: any | null;
  busy: boolean;
  runAction: RunActionFn;
  onDiffReport: (rpt: any) => void;
}

function hasMixedRecentSchemas(observations: any[]): boolean {
  const recentJson = observations.slice(0, 3).filter((o) => o.body_json);
  if (recentJson.length < 2) return false;
  const sig0 = Object.keys(recentJson[0].body_json).sort().join(",");
  return recentJson.some((o) => Object.keys(o.body_json).sort().join(",") !== sig0);
}

export function DriftView({
  selectedEp,
  observations,
  diffReport,
  busy,
  runAction,
  onDiffReport
}: DriftViewProps) {
  const mixed = hasMixedRecentSchemas(observations);
  const findings: any[] = Array.isArray(diffReport?.findings) ? diffReport.findings : [];
  const structuralCount = findings.filter((f) =>
    String(f.category || f.kind || "").toUpperCase().includes("STRUCT") ||
    ["FIELD_RENAMED", "FIELD_REMOVED", "FIELD_ADDED", "ENVELOPE_CHANGED"].includes(
      String(f.kind || "").toUpperCase()
    )
  ).length;
  const semanticCount = findings.filter((f) =>
    String(f.category || f.kind || "").toUpperCase().includes("SEMANTIC") ||
    ["TYPE_CHANGED", "FORMAT_CHANGED", "SCALE_CHANGED", "DEFAULT_CHANGED"].includes(
      String(f.kind || "").toUpperCase()
    )
  ).length;
  const operationalCount = Math.max(0, findings.length - structuralCount - semanticCount);

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">Drift Intelligence</h1>
          <p className="page-subtitle">
            Learn behavioural baselines and detect structural, semantic, and operational drift.
          </p>
        </div>
        <div className="row">
          <button
            type="button"
            data-tour="save-fingerprint"
            disabled={busy || !selectedEp}
            onClick={() =>
              runAction("Save Baseline Fingerprint", async () => {
                await apiJson("/api/fingerprint", {
                  method: "POST",
                  body: JSON.stringify({ endpoint_id: selectedEp, limit: mixed ? 1 : 3 })
                });
              })
            }
          >
            Save Baseline Fingerprint
          </button>
          <button
            type="button"
            className="primary"
            data-tour="run-drift-diff"
            disabled={busy || !selectedEp}
            onClick={() =>
              runAction("Detect Drift", async () => {
                const rpt = await apiJson(
                  `/api/diff?endpoint_id=${encodeURIComponent(selectedEp)}&limit=1`
                );
                onDiffReport(rpt);
              })
            }
          >
            Run Drift Diff
          </button>
        </div>
      </div>

      <section className="kpi-strip" aria-label="Change Intelligence KPIs">
        <div className="kpi">
          <div className="kpi-label">Structural Changes</div>
          <div className="kpi-val">{diffReport ? structuralCount : "N/A"}</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Semantic Changes</div>
          <div className="kpi-val">{diffReport ? semanticCount : "N/A"}</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Operational Changes</div>
          <div className="kpi-val">{diffReport ? operationalCount : "N/A"}</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Verdict / Confidence</div>
          <div className="kpi-val" style={{ fontSize: 18 }}>
            {diffReport
              ? `${diffReport.verdict?.classification ?? "UNKNOWN"} (${Math.round(
                  Number(diffReport.verdict?.confidence ?? 0) * 100
                )}%)`
              : "N/A"}
          </div>
        </div>
      </section>

      <div className="panel">
        <div className="panel-header">
          <h2 className="panel-title">Behavioural Drift Report</h2>
        </div>

        {!diffReport ? (
          <p className="mono muted">
            {selectedEp
              ? "Save a baseline fingerprint from healthy observations, then click 'Run Drift Diff'."
              : "Select an endpoint from the top bar to evaluate drift."}
          </p>
        ) : (
          <div>
            <div className="row" style={{ marginBottom: 12 }}>
              <StatusBadge status={diffReport.verdict.classification} />
              <span className="mono">
                score={diffReport.verdict.impact_score}/100 ({diffReport.verdict.impact_tier})
              </span>
              <span className="mono muted">{diffReport.summary}</span>
            </div>
            <div className="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>Pointer</th>
                    <th>Dimension</th>
                    <th>Kind</th>
                    <th>Class</th>
                    <th>Rationale</th>
                  </tr>
                </thead>
                <tbody>
                  {diffReport.explanations.map((ex: any) => (
                    <tr key={ex.event.event_id}>
                      <td className="mono">{ex.event.json_pointer}</td>
                      <td>{ex.dimension}</td>
                      <td className="mono">{ex.event.drift_kind}</td>
                      <td>
                        <StatusBadge status={ex.classification} />
                      </td>
                      <td>{ex.rationale}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}
      </div>
    </>
  );
}
