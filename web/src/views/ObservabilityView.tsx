import { useState } from "react";
import { apiJson } from "../api";
import { StatusBadge } from "../components/StatusBadge";
import { Endpoint, Notice, RunActionFn } from "../types";

interface ObservabilityViewProps {
  endpoints: Endpoint[];
  selectedEp: string;
  observations: any[];
  busy: boolean;
  runAction: RunActionFn;
  onEndpointRegistered: (epId: string) => Promise<void>;
  onNotice: (n: Notice) => void;
  setBusy: (b: boolean) => void;
}

export function ObservabilityView({
  endpoints,
  selectedEp,
  observations,
  busy,
  runAction,
  onEndpointRegistered,
  onNotice,
  setBusy
}: ObservabilityViewProps) {
  const [newEpId, setNewEpId] = useState<string>("");
  const [newService, setNewService] = useState<string>("");
  const [newMethod, setNewMethod] = useState<string>("GET");
  const [newPath, setNewPath] = useState<string>("/users/usr_1");
  const [newBaseUrl, setNewBaseUrl] = useState<string>("http://127.0.0.1:9101");
  const [formError, setFormError] = useState<string | null>(null);

  async function handleRegisterEndpoint(e: React.FormEvent) {
    e.preventDefault();
    setFormError(null);
    const id = newEpId.trim();
    const svc = newService.trim();
    const path = newPath.trim();
    const base = newBaseUrl.trim();
    if (!id || !/^[A-Za-z0-9._-]+$/.test(id)) {
      setFormError("Endpoint ID is required (letters, numbers, '-', '_', '.').");
      return;
    }
    if (!svc || !/^[A-Za-z0-9._-]+$/.test(svc)) {
      setFormError("Service Name is required (letters, numbers, '-', '_', '.').");
      return;
    }
    if (!path.startsWith("/") || /\s/.test(path)) {
      setFormError("API Path must start with '/' and contain no whitespace.");
      return;
    }
    try {
      const parsed = new URL(base);
      if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
        setFormError("Base URL must use https:// or http:// (local loopback only).");
        return;
      }
    } catch {
      setFormError("Base URL must be a valid URL (e.g. https://api.example.com).");
      return;
    }

    setBusy(true);
    onNotice(null);
    try {
      const created = await apiJson<Endpoint>("/api/endpoints", {
        method: "POST",
        body: JSON.stringify({
          endpoint_id: id,
          service_name: svc,
          method: newMethod,
          path_template: path,
          base_url: base
        })
      });
      setNewEpId("");
      setNewService("");
      await onEndpointRegistered(created.endpoint_id);
      onNotice({ kind: "ok", text: `Endpoint '${created.endpoint_id}' registered and selected.` });
    } catch (err: any) {
      setFormError(err.message);
      onNotice({ kind: "err", text: `Register Endpoint failed: ${err.message}` });
    } finally {
      setBusy(false);
    }
  }

  const totalObs = observations.length;
  const okObs = observations.filter(
    (o) => o.status_code && o.status_code >= 200 && o.status_code < 400
  ).length;
  const count429 = observations.filter((o) => o.status_code === 429).length;
  const countErr = totalObs - okObs;
  const successRateLabel = totalObs > 0 ? `${Math.round((okObs / totalObs) * 100)}%` : "N/A";
  const p95LatencyLabel = (() => {
    if (totalObs < 2) return "N/A";
    const sorted = observations
      .map((o) => Number(o.latency_ms ?? 0))
      .sort((a, b) => a - b);
    const idx = Math.min(sorted.length - 1, Math.ceil(0.95 * sorted.length) - 1);
    return `${sorted[idx]} ms`;
  })();

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">API Observability</h1>
          <p className="page-subtitle">
            Register upstream API endpoints and execute live SSRF-protected HTTP observations.
          </p>
        </div>
        <button
          type="button"
          className="primary"
          data-tour="observe-now"
          disabled={busy || !selectedEp}
          onClick={() =>
            runAction("Observe", async () => {
              await apiJson("/api/observe", {
                method: "POST",
                body: JSON.stringify({ endpoint_id: selectedEp })
              });
            })
          }
        >
          Observe Now
        </button>
      </div>

      <section className="kpi-strip" aria-label="Observability KPIs">
        <div className="kpi">
          <div className="kpi-label">Observation Success</div>
          <div className="kpi-val">{successRateLabel}</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">P95 Latency</div>
          <div className="kpi-val">{p95LatencyLabel}</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">429 Rate Limits</div>
          <div className="kpi-val">{count429}</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Total Errors (4xx/5xx)</div>
          <div className="kpi-val">{countErr}</div>
        </div>
      </section>

      <div className="panel">
        <div className="panel-header">
          <h2 className="panel-title">Recent HTTP Observations ({observations.length})</h2>
        </div>
        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Observation ID</th>
                <th>Status</th>
                <th>Outcome</th>
                <th>Latency</th>
                <th>Payload / Error</th>
              </tr>
            </thead>
            <tbody>
              {observations.length === 0 ? (
                <tr>
                  <td colSpan={5} className="mono muted">
                    {selectedEp
                      ? "No observations yet for this endpoint. Click 'Observe Now' above."
                      : "Register and select an endpoint below to begin observing."}
                  </td>
                </tr>
              ) : (
                observations.map((o) => (
                  <tr key={o.observation_id}>
                    <td className="mono">{o.observation_id}</td>
                    <td className="mono">{o.status_code ?? "-"}</td>
                    <td>
                      <StatusBadge status={o.outcome} />
                    </td>
                    <td className="mono">{o.latency_ms} ms</td>
                    <td className="mono">
                      {o.body_json ? JSON.stringify(o.body_json) : o.error_message ?? "-"}
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>

      <div className="panel" data-tour="register-endpoint">
        <div className="panel-header">
          <h2 className="panel-title">Register Upstream Endpoint</h2>
        </div>
        {formError && <div className="banner err">{formError}</div>}
        <form onSubmit={handleRegisterEndpoint}>
          <div className="row" style={{ marginBottom: 10 }}>
            <input
              aria-label="Endpoint ID"
              placeholder="Endpoint ID (e.g. cust-user-1)"
              style={{ flex: "1 1 200px" }}
              value={newEpId}
              onChange={(e) => setNewEpId(e.target.value)}
            />
            <input
              aria-label="Service Name"
              placeholder="Service (e.g. customer)"
              style={{ flex: "1 1 170px" }}
              value={newService}
              onChange={(e) => setNewService(e.target.value)}
            />
            <select
              aria-label="HTTP Method"
              value={newMethod}
              onChange={(e) => setNewMethod(e.target.value)}
            >
              <option value="GET">GET</option>
              <option value="POST">POST</option>
              <option value="PUT">PUT</option>
              <option value="PATCH">PATCH</option>
              <option value="DELETE">DELETE</option>
            </select>
            <input
              aria-label="API Path"
              placeholder="Path (e.g. /users/usr_1)"
              style={{ flex: "1 1 170px" }}
              value={newPath}
              onChange={(e) => setNewPath(e.target.value)}
            />
            <input
              aria-label="Base URL"
              placeholder="Base URL (e.g. https://api.example.com)"
              style={{ flex: "2 1 240px" }}
              value={newBaseUrl}
              onChange={(e) => setNewBaseUrl(e.target.value)}
            />
            <button className="primary" type="submit" disabled={busy}>
              Register Endpoint
            </button>
          </div>
        </form>
      </div>

      <div className="panel">
        <div className="panel-header">
          <h2 className="panel-title">Registered Endpoints ({endpoints.length})</h2>
        </div>
        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th>ID</th>
                <th>Service</th>
                <th>Method &amp; Path</th>
                <th>Base URL</th>
              </tr>
            </thead>
            <tbody>
              {endpoints.length === 0 ? (
                <tr>
                  <td colSpan={4} className="mono muted">
                    No endpoints registered yet. Use the Register Endpoint form above to add one.
                  </td>
                </tr>
              ) : (
                endpoints.map((ep) => (
                  <tr key={ep.endpoint_id}>
                    <td className="mono">{ep.endpoint_id}</td>
                    <td>{ep.service_name}</td>
                    <td className="mono">
                      {ep.method} {ep.path_template}
                    </td>
                    <td className="mono">{ep.base_url}</td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>
    </>
  );
}
