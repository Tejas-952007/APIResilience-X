import { apiJson } from "../api";
import { StatusBadge } from "../components/StatusBadge";
import { RunActionFn } from "../types";

interface SimulatorViewProps {
  simServices: any[];
  simSelections: Record<string, string>;
  onSelectScenario: (serviceId: string, scenario: string) => void;
  busy: boolean;
  runAction: RunActionFn;
}

export function SimulatorView({
  simServices,
  simSelections,
  onSelectScenario,
  busy,
  runAction
}: SimulatorViewProps) {
  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">Simulator Management</h1>
          <p className="page-subtitle">
            Control local Customer, Payment, and Inventory services to inject or reset API drift.
          </p>
        </div>
        <button
          type="button"
          disabled={busy || simServices.every((s) => !s.reachable)}
          onClick={() =>
            runAction("Reset All Simulators", async () => {
              await apiJson("/api/sim/reset", {
                method: "POST",
                body: JSON.stringify({ service_id: "all" })
              });
            })
          }
        >
          Reset All to Baseline
        </button>
      </div>

      <div className="panel" data-tour="sim-controls">
        <div className="panel-header">
          <h2 className="panel-title">Simulated Upstream Services ({simServices.length})</h2>
        </div>
        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Service</th>
                <th>Status</th>
                <th>Active Scenario</th>
                <th>Control</th>
              </tr>
            </thead>
            <tbody>
              {simServices.length === 0 ? (
                <tr>
                  <td colSpan={4} className="mono muted">
                    No simulator services configured.
                  </td>
                </tr>
              ) : (
                simServices.map((s) => {
                  const active = s.active_scenario || "unknown";
                  const isBaseline = active === "baseline";
                  return (
                    <tr key={s.service_id}>
                      <td>
                        <div style={{ fontWeight: 600 }}>{s.label}</div>
                        <div className="mono muted">{s.base_url}</div>
                      </td>
                      <td>
                        <StatusBadge status={s.reachable ? "ONLINE" : "OFFLINE"} />
                        {s.error && (
                          <div className="mono muted" style={{ marginTop: 4 }}>
                            {s.error}
                          </div>
                        )}
                      </td>
                      <td>
                        <StatusBadge status={isBaseline ? "BASELINE" : active} />
                      </td>
                      <td>
                        <div className="row">
                          <select
                            aria-label={`${s.service_id} scenario`}
                            disabled={busy || !s.reachable}
                            value={simSelections[s.service_id] || "baseline"}
                            onChange={(e) => onSelectScenario(s.service_id, e.target.value)}
                          >
                            {s.supported_scenarios.map((sc: string) => (
                              <option key={sc} value={sc}>
                                {sc}
                              </option>
                            ))}
                          </select>
                          <button
                            type="button"
                            className="primary"
                            disabled={busy || !s.reachable}
                            onClick={() =>
                              runAction(`Activate ${s.service_id} scenario`, async () => {
                                await apiJson("/api/sim/scenario", {
                                  method: "POST",
                                  body: JSON.stringify({
                                    service_id: s.service_id,
                                    scenario: simSelections[s.service_id] || "baseline"
                                  })
                                });
                              })
                            }
                          >
                            Activate
                          </button>
                          <button
                            type="button"
                            disabled={busy || !s.reachable || isBaseline}
                            onClick={() =>
                              runAction(`Reset ${s.service_id} to baseline`, async () => {
                                await apiJson("/api/sim/reset", {
                                  method: "POST",
                                  body: JSON.stringify({ service_id: s.service_id })
                                });
                                onSelectScenario(s.service_id, "baseline");
                              })
                            }
                          >
                            Reset
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>
    </>
  );
}
