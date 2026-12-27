import { Endpoint, NavId, Overview } from "../types";
import { StatusBadge } from "../components/StatusBadge";

interface OverviewViewProps {
  overview: Overview | null;
  endpoints: Endpoint[];
  selectedEp: string;
  observations: any[];
  diffReport: any | null;
  deps: { nodes: any[]; edges: any[] };
  simServices: any[];
  impactRuns: any[];
  adapters: any[];
  onNavigate: (id: NavId) => void;
  onSelectEndpoint: (epId: string) => void;
}

function LatencyTrendChart({
  observations,
  selectedEp
}: {
  observations: any[];
  selectedEp: string;
}) {
  // Observations arrive newest-first; reverse for chronological left-to-right plot.
  const series = [...observations].slice(0, 14).reverse();

  if (series.length === 0) {
    return (
      <div className="muted" style={{ padding: "24px 0", fontSize: 13.5 }}>
        No observations recorded yet for <span className="mono">{selectedEp || "this endpoint"}</span>.
        Click <strong>Observe Endpoints</strong> to capture real latency and payload data.
      </div>
    );
  }

  const latencies = series.map((o) => Number(o.latency_ms ?? 0));
  const maxLat = Math.max(10, ...latencies);
  const avgLat = Math.round(latencies.reduce((a, b) => a + b, 0) / latencies.length);
  const okCount = series.filter((o) => o.status_code && o.status_code >= 200 && o.status_code < 400).length;
  const rate429Count = series.filter((o) => o.status_code === 429).length;
  const errCount = series.length - okCount - rate429Count;
  const successRate = Math.round((okCount / series.length) * 100);

  const W = 520;
  const H = 175;
  const padL = 38;
  const padR = 14;
  const padT = 18;
  const padB = 30;
  const plotW = W - padL - padR;
  const plotH = H - padT - padB;

  const pts = series.map((o, i) => {
    const x = series.length === 1 ? padL + plotW / 2 : padL + (i / (series.length - 1)) * plotW;
    const val = Number(o.latency_ms ?? 0);
    const y = padT + plotH - (val / maxLat) * plotH;
    return { x, y, val, status: o.status_code, id: o.observation_id };
  });

  const linePath = pts.map((p, i) => `${i === 0 ? "M" : "L"} ${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(" ");
  const areaPath =
    pts.length > 1
      ? `${linePath} L ${pts[pts.length - 1].x.toFixed(1)} ${(padT + plotH).toFixed(1)} L ${pts[0].x.toFixed(1)} ${(padT + plotH).toFixed(1)} Z`
      : "";

  return (
    <div>
      <div className="chart-stats">
        <span>
          Endpoint: <strong className="mono">{selectedEp}</strong>
        </span>
        <span>
          Avg Latency: <strong>{avgLat} ms</strong>
        </span>
        <span>
          Success: <strong>{successRate}%</strong>
        </span>
        {rate429Count > 0 && (
          <span className="badge warn">429 Rate-Limit: {rate429Count}</span>
        )}
        {errCount > 0 && <span className="badge bad">5xx / Errors: {errCount}</span>}
      </div>
      <svg
        className="chart-svg"
        viewBox={`0 0 ${W} ${H}`}
        role="img"
        aria-label="Observation latency and HTTP status trend chart"
      >
        <defs>
          <linearGradient id="latFill" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#F07836" stopOpacity="0.32" />
            <stop offset="100%" stopColor="#F07836" stopOpacity="0.02" />
          </linearGradient>
        </defs>

        {[0, 0.5, 1].map((t, idx) => {
          const y = padT + plotH * (1 - t);
          const label = Math.round(maxLat * t);
          return (
            <g key={idx}>
              <line
                x1={padL}
                y1={y}
                x2={W - padR}
                y2={y}
                stroke="rgba(255,255,255,0.08)"
                strokeDasharray="3 3"
              />
              <text x={padL - 6} y={y + 4} textAnchor="end" fontSize="10.5" fill="#9CA3AF">
                {label}ms
              </text>
            </g>
          );
        })}

        {areaPath && <path d={areaPath} fill="url(#latFill)" />}
        {pts.length > 1 && (
          <path d={linePath} fill="none" stroke="#F07836" strokeWidth="2.2" strokeLinejoin="round" />
        )}

        {pts.map((p, idx) => {
          const ok = p.status && p.status >= 200 && p.status < 400;
          const is429 = p.status === 429;
          const color = ok ? "#22C55E" : is429 ? "#F59E0B" : "#EF4444";
          return (
            <g key={p.id || idx}>
              <circle cx={p.x} cy={p.y} r="5" fill={color} stroke="#18191C" strokeWidth="1.5">
                <title>
                  {p.id}: {p.val}ms (HTTP {p.status ?? "ERR"})
                </title>
              </circle>
              {!ok && (
                <text
                  x={p.x}
                  y={Math.max(12, p.y - 8)}
                  textAnchor="middle"
                  fontSize="10"
                  fontWeight="700"
                  fill={color}
                >
                  {p.status ?? "ERR"}
                </text>
              )}
              {(idx === 0 || idx === pts.length - 1) && (
                <text x={p.x} y={H - 8} textAnchor="middle" fontSize="10.5" fill="#9CA3AF">
                  #{idx + 1}
                </text>
              )}
            </g>
          );
        })}
      </svg>
      <div className="row muted" style={{ fontSize: 12, marginTop: 6 }}>
        <span>● Green = 2xx OK</span>
        <span>● Amber = 429 Rate Limit</span>
        <span>● Red = 5xx / Transport Error</span>
      </div>
    </div>
  );
}

function StatusBreakdownCard({
  observations,
  selectedEp
}: {
  observations: any[];
  selectedEp: string;
}) {
  const total = observations.length;
  const ok2xx = observations.filter((o) => o.status_code && o.status_code >= 200 && o.status_code < 400).length;
  const err429 = observations.filter((o) => o.status_code === 429).length;
  const err5xx = observations.filter((o) => o.status_code && o.status_code >= 500).length;
  const otherErr = Math.max(0, total - ok2xx - err429 - err5xx);

  const buckets = [
    { label: "2xx Healthy", count: ok2xx, color: "#22C55E", hint: "Normal JSON responses" },
    { label: "429 Rate Limit", count: err429, color: "#F59E0B", hint: "Upstream throttling" },
    { label: "5xx Outage", count: err5xx, color: "#EF4444", hint: "Service unavailable" },
    { label: "Transport / 4xx", count: otherErr, color: "#8B5CF6", hint: "Timeouts, SSRF, or 4xx" }
  ];

  return (
    <div className="panel" style={{ marginBottom: 16 }}>
      <div className="panel-header">
        <h2 className="panel-title">
          HTTP Status &amp; Operational Failure Breakdown ({selectedEp || "all"})
        </h2>
        <span className="mono muted">{total} total observation(s)</span>
      </div>
      {total === 0 ? (
        <div className="muted" style={{ fontSize: 13.5 }}>
          Observe an endpoint (or trigger 429/503 in Simulator Management) to see failure
          distribution.
        </div>
      ) : (
        <>
          <div className="adapter-bar" style={{ height: 14 }} aria-label="HTTP status distribution">
            {buckets.map(
              (b) =>
                b.count > 0 && (
                  <div
                    key={b.label}
                    style={{ width: `${(b.count / total) * 100}%`, background: b.color }}
                    title={`${b.label}: ${b.count}/${total}`}
                  />
                )
            )}
          </div>
          <div className="kpi-strip" style={{ marginBottom: 0 }}>
            {buckets.map((b) => (
              <div key={b.label} className="kpi" style={{ borderLeft: `3px solid ${b.color}` }}>
                <div className="kpi-label">{b.label}</div>
                <div className="kpi-val">{b.count}</div>
                <div className="muted" style={{ fontSize: 11.5, marginTop: 2 }}>
                  {b.hint}
                </div>
              </div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

function ImpactScoreChart({ impactRuns }: { impactRuns: any[] }) {
  const series = [...impactRuns].slice(0, 12).reverse();

  if (series.length === 0) {
    return (
      <div className="muted" style={{ padding: "24px 0", fontSize: 13.5 }}>
        No blast-radius impact runs recorded yet. Run <strong>Analyze Dependency Impact</strong> to
        visualize risk scores across downstream consumers.
      </div>
    );
  }

  const scores = series.map((r) => Number(r.overall_impact_score ?? r.overall_score ?? 0));
  const latest = series[series.length - 1];
  const latestScore = Number(latest?.overall_impact_score ?? latest?.overall_score ?? 0);
  const latestBlast = Number(latest?.blast_radius_count ?? latest?.blast_radius ?? 0);
  const peak = Math.max(...scores);

  const W = 520;
  const H = 165;
  const padL = 36;
  const padR = 14;
  const padT = 16;
  const padB = 28;
  const plotW = W - padL - padR;
  const plotH = H - padT - padB;
  const barSlot = plotW / Math.max(1, series.length);
  const barW = Math.min(28, Math.max(10, barSlot * 0.62));

  return (
    <div>
      <div className="chart-stats">
        <span>
          Runs Shown: <strong>{series.length}</strong>
        </span>
        <span>
          Latest Score: <strong>{latestScore}/100</strong>
        </span>
        <span>
          Peak Risk: <strong>{peak}/100</strong>
        </span>
        <span>
          Latest Blast Radius: <strong>{latestBlast} node(s)</strong>
        </span>
      </div>
      <svg
        className="chart-svg"
        viewBox={`0 0 ${W} ${H}`}
        role="img"
        aria-label="Blast radius and impact risk score history chart"
      >
        {[0, 50, 100].map((v) => {
          const y = padT + plotH - (v / 100) * plotH;
          return (
            <g key={v}>
              <line
                x1={padL}
                y1={y}
                x2={W - padR}
                y2={y}
                stroke="rgba(255,255,255,0.08)"
                strokeDasharray="3 3"
              />
              <text x={padL - 6} y={y + 4} textAnchor="end" fontSize="10.5" fill="#9CA3AF">
                {v}
              </text>
            </g>
          );
        })}

        {series.map((run, idx) => {
          const score = Math.min(
            100,
            Math.max(0, Number(run.overall_impact_score ?? run.overall_score ?? 0))
          );
          const blast = Number(run.blast_radius_count ?? run.blast_radius ?? 0);
          const tier = String(run.overall_tier ?? run.severity ?? "").toUpperCase();
          const barH = Math.max(4, (score / 100) * plotH);
          const x = padL + idx * barSlot + (barSlot - barW) / 2;
          const y = padT + plotH - barH;
          const fill =
            tier.includes("P0") || tier.includes("P1") || score >= 50
              ? "#EF4444"
              : tier.includes("P2") || score >= 25
              ? "#F59E0B"
              : "#22C55E";
          return (
            <g key={run.run_id || idx}>
              <rect x={x} y={y} width={barW} height={barH} rx="3" fill={fill} opacity="0.88">
                <title>
                  {run.run_id}: score {score}/100 ({tier || "TIER"}) · blast={blast}
                </title>
              </rect>
              <text
                x={x + barW / 2}
                y={y - 4}
                textAnchor="middle"
                fontSize="10"
                fill="#E5E7EB"
              >
                {score}
              </text>
            </g>
          );
        })}
      </svg>
    </div>
  );
}

export function OverviewView({
  overview,
  endpoints,
  selectedEp,
  observations,
  diffReport,
  deps,
  simServices,
  impactRuns,
  adapters,
  onNavigate,
  onSelectEndpoint
}: OverviewViewProps) {
  const activeAdapters = adapters.filter(
    (a) => String(a.proposal?.lifecycle_state || "").toUpperCase() === "ACTIVE"
  );
  const awaitingApprovalAdapters = adapters.filter((a) => {
    const lc = String(a.proposal?.lifecycle_state || "").toUpperCase();
    return (
      lc === "PROPOSED" ||
      lc === "VALIDATED" ||
      lc === "REGRESSION_PASSED" ||
      lc === "AWAITING_APPROVAL"
    );
  });
  const pendingAdapters = awaitingApprovalAdapters;
  const driftedSims = simServices.filter(
    (s) => s.reachable && s.active_scenario && s.active_scenario !== "baseline"
  );
  const latestObs = observations[0] ?? null;
  const latestObsFailed =
    latestObs && (!latestObs.status_code || latestObs.status_code >= 400);
  const degradedCount = Math.max(driftedSims.length, latestObsFailed ? 1 : 0);

  const driftClassification = String(diffReport?.verdict?.classification || "");
  const hasBreakingDrift =
    driftClassification === "BREAKING" || driftClassification === "POTENTIALLY_BREAKING";
  const detectedChangesCount = diffReport ? (diffReport.findings?.length ?? 0) : null;

  const latestImpact =
    impactRuns.find((r) => !selectedEp || r.endpoint_id === selectedEp) ?? impactRuns[0] ?? null;
  const affectedComponentsCount = latestImpact
    ? Number(latestImpact.blast_radius_count ?? latestImpact.blast_radius ?? 0)
    : null;
  const latestImpactScore = latestImpact
    ? Number(latestImpact.overall_impact_score ?? latestImpact.overall_score ?? 0)
    : null;

  const selectedEpAdapter =
    adapters.find((a) => !selectedEp || a.proposal?.spec?.endpoint_id === selectedEp) ?? null;
  const selectedEpLc = String(selectedEpAdapter?.proposal?.lifecycle_state || "").toUpperCase();
  const verifiedRecoveriesCount = adapters.filter(
    (a) =>
      String(a.proposal?.lifecycle_state || "").toUpperCase() === "ACTIVE" &&
      Array.isArray(a.regressions) &&
      a.regressions.some((r: any) => r.passed)
  ).length;

  // Funnel counts across all adapters
  const funnelCounts = {
    proposed: adapters.filter((a) => String(a.proposal?.lifecycle_state || "").toUpperCase() === "PROPOSED").length,
    validated: adapters.filter((a) => {
      const lc = String(a.proposal?.lifecycle_state || "").toUpperCase();
      return lc === "VALIDATED" || lc === "REGRESSION_PASSED" || lc === "AWAITING_APPROVAL";
    }).length,
    approved: adapters.filter((a) => String(a.proposal?.lifecycle_state || "").toUpperCase() === "APPROVED").length,
    active: activeAdapters.length
  };

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">Workspace Overview</h1>
          <p className="page-subtitle">
            Adaptive runtime control plane for detecting undocumented API changes, mapping blast
            radius, and recovering safely.
          </p>
        </div>
        <div className="row">
          <button type="button" className="primary" onClick={() => onNavigate("observability")}>
            Observe Endpoints
          </button>
          <button type="button" onClick={() => onNavigate("topology")}>
            Dependency Topology
          </button>
          <button type="button" onClick={() => onNavigate("simulator")}>
            Simulator Control
          </button>
        </div>
      </div>

      {/* Problem-Statement Resilience Pipeline */}
      <section className="pipeline-strip" aria-label="Adaptive API resilience lifecycle">
        <button
          type="button"
          className={`pipeline-step ${observations.length > 0 ? "ok" : ""}`}
          onClick={() => onNavigate("observability")}
        >
          <span className="pipeline-step-kicker">1. Observe</span>
          <span className="pipeline-step-title">Live HTTP Telemetry</span>
          <span className="pipeline-step-meta">
            {observations.length} sample(s) on {selectedEp || "selected endpoint"}
          </span>
        </button>

        <button
          type="button"
          className={`pipeline-step ${
            hasBreakingDrift ? "bad" : diffReport ? "ok" : driftedSims.length > 0 ? "warn" : ""
          }`}
          onClick={() => onNavigate("drift")}
        >
          <span className="pipeline-step-kicker">2. Detect Drift</span>
          <span className="pipeline-step-title">Behavioural Diff</span>
          <span className="pipeline-step-meta">
            {diffReport
              ? `${driftClassification} (${diffReport.findings?.length ?? 0} finding(s))`
              : driftedSims.length > 0
              ? `${driftedSims.length} simulator(s) drifted — run diff`
              : "Run Drift Diff to check"}
          </span>
        </button>

        <button
          type="button"
          className={`pipeline-step ${deps.nodes.length > 0 ? "ok" : "warn"}`}
          onClick={() => onNavigate("topology")}
        >
          <span className="pipeline-step-kicker">3. Map Impact</span>
          <span className="pipeline-step-title">Dependency Topology</span>
          <span className="pipeline-step-meta">
            {deps.nodes.length} node(s) · {deps.edges.length} edge(s)
          </span>
        </button>

        <button
          type="button"
          className={`pipeline-step ${
            activeAdapters.length > 0 ? "ok" : pendingAdapters.length > 0 ? "warn" : ""
          }`}
          onClick={() => onNavigate("adapters")}
        >
          <span className="pipeline-step-kicker">4. Recover</span>
          <span className="pipeline-step-title">Safe Pure-Data Adapter</span>
          <span className="pipeline-step-meta">
            {activeAdapters.length} active · {pendingAdapters.length} in progress
          </span>
        </button>

        <button
          type="button"
          className={`pipeline-step ${overview?.audit_chain_verified ? "ok" : "bad"}`}
          onClick={() => onNavigate("audit")}
        >
          <span className="pipeline-step-kicker">5. Verify Trust</span>
          <span className="pipeline-step-title">Tamper-Evident Audit</span>
          <span className="pipeline-step-meta">
            {overview?.audit_chain_verified
              ? `Verified (#${overview.audit_chain_seq ?? 0})`
              : "Check audit chain"}
          </span>
        </button>
      </section>

      {/* 6 Headline KPIs (APIResilience-X KPI Framework) */}
      <section className="kpi-strip" aria-label="Resilience Overview KPIs">
        <div className="kpi">
          <div className="kpi-label">Monitored Dependencies</div>
          <div className="kpi-val">{overview?.endpoints_count ?? endpoints.length}</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Degraded Dependencies</div>
          <div className="kpi-val" style={{ color: degradedCount > 0 ? "#F59E0B" : "#22C55E" }}>
            {degradedCount}
          </div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Detected Changes</div>
          <div className="kpi-val">
            {detectedChangesCount !== null ? detectedChangesCount : "N/A"}
          </div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Affected Components</div>
          <div className="kpi-val">
            {affectedComponentsCount !== null ? affectedComponentsCount : "N/A"}
          </div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Awaiting Approval</div>
          <div className="kpi-val">{awaitingApprovalAdapters.length}</div>
        </div>
        <div className="kpi">
          <div className="kpi-label">Verified Recoveries</div>
          <div className="kpi-val" style={{ color: verifiedRecoveriesCount > 0 ? "#22C55E" : undefined }}>
            {verifiedRecoveriesCount}
          </div>
        </div>
      </section>

      {/* Signature Feature: Risk-to-Recovery Journey + Recovery Funnel */}
      <div className="grid-2" style={{ marginBottom: 16 }}>
        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">
              Risk-to-Recovery Journey ({selectedEp || "No endpoint"})
            </h2>
            <button type="button" onClick={() => onNavigate("adapters")}>
              Open Recovery
            </button>
          </div>
          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div>
                <strong>1. Dependency Observed</strong>
                <div className="muted" style={{ fontSize: 12.5 }}>
                  {observations.length} observation(s) captured
                </div>
              </div>
              <StatusBadge status={observations.length > 0 ? "CAPTURED" : "PENDING"} />
            </div>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div>
                <strong>2. Behaviour Changed</strong>
                <div className="muted" style={{ fontSize: 12.5 }}>
                  {diffReport ? diffReport.summary : "Run Drift Diff to inspect schema/semantics"}
                </div>
              </div>
              <StatusBadge
                status={
                  hasBreakingDrift
                    ? "DETECTED"
                    : diffReport
                    ? driftClassification
                    : "NOT_CHECKED"
                }
              />
            </div>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div>
                <strong>3. Application Impact</strong>
                <div className="muted" style={{ fontSize: 12.5 }}>
                  {latestImpact
                    ? `${affectedComponentsCount} affected · score ${latestImpactScore}/100 (${latestImpact.overall_tier})`
                    : "Run Impact Analysis to map blast radius"}
                </div>
              </div>
              <StatusBadge status={latestImpact ? latestImpact.overall_tier : "PENDING"} />
            </div>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div>
                <strong>4. Safe Adapter &amp; Approval</strong>
                <div className="muted" style={{ fontSize: 12.5 }}>
                  {selectedEpAdapter
                    ? `${selectedEpAdapter.proposal.spec.adapter_id} (${selectedEpAdapter.proposal.safety_class})`
                    : "No adapter proposed for this endpoint yet"}
                </div>
              </div>
              <StatusBadge status={selectedEpLc || "NONE"} />
            </div>
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div>
                <strong>5. Verified Recovery &amp; Audit</strong>
                <div className="muted" style={{ fontSize: 12.5 }}>
                  Audit Chain:{" "}
                  {overview?.audit_chain_verified
                    ? `Verified (#${overview.audit_chain_seq ?? 0})`
                    : "Unverified"}
                </div>
              </div>
              <StatusBadge
                status={
                  verifiedRecoveriesCount > 0 && overview?.audit_chain_verified
                    ? "VERIFIED"
                    : "AWAITING"
                }
              />
            </div>
          </div>
        </div>

        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">Recovery Funnel (Safety Gates)</h2>
            <span className="mono muted">{adapters.length} total proposal(s)</span>
          </div>
          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            {[
              { label: "1. Proposed", count: funnelCounts.proposed, color: "#3B82F6" },
              { label: "2. Validated / Regressed", count: funnelCounts.validated, color: "#F59E0B" },
              { label: "3. Human Approved", count: funnelCounts.approved, color: "#A855F7" },
              { label: "4. Active & Protecting", count: funnelCounts.active, color: "#22C55E" }
            ].map((stage) => {
              const pct =
                adapters.length > 0 ? Math.round((stage.count / adapters.length) * 100) : 0;
              return (
                <div key={stage.label}>
                  <div className="row" style={{ justifyContent: "space-between", fontSize: 13 }}>
                    <span>{stage.label}</span>
                    <span className="mono">
                      {stage.count} ({pct}%)
                    </span>
                  </div>
                  <div className="adapter-bar" style={{ height: 8, margin: "4px 0 0" }}>
                    <div style={{ width: `${pct}%`, background: stage.color }} />
                  </div>
                </div>
              );
            })}
            <div className="muted" style={{ fontSize: 12, marginTop: 4 }}>
              Impact Score Tiers: 0–24 P3_LOW · 25–49 P2_MEDIUM · 50–79 P1_HIGH · 80–100
              P0_CRITICAL (rule-based impact, not outage probability).
            </div>
          </div>
        </div>
      </div>

      {/* Real Data Visualizations */}
      <div className="grid-2" style={{ marginBottom: 16 }}>
        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">Observation Latency &amp; Status Trend</h2>
            <button type="button" onClick={() => onNavigate("observability")}>
              Inspect Telemetry
            </button>
          </div>
          <LatencyTrendChart observations={observations} selectedEp={selectedEp} />
        </div>

        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">Blast-Radius Risk Score Trend</h2>
            <button type="button" onClick={() => onNavigate("impact")}>
              Open Impact Analysis
            </button>
          </div>
          <ImpactScoreChart impactRuns={impactRuns} />
        </div>
      </div>

      <StatusBreakdownCard observations={observations} selectedEp={selectedEp} />

      <div className="grid-2">
        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">Registered Endpoints ({endpoints.length})</h2>
            <button type="button" onClick={() => onNavigate("observability")}>
              Manage
            </button>
          </div>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Endpoint</th>
                  <th>Method &amp; Path</th>
                  <th>Service</th>
                </tr>
              </thead>
              <tbody>
                {endpoints.length === 0 ? (
                  <tr>
                    <td colSpan={3} className="mono muted">
                      No endpoints registered. Go to API Observability to add one.
                    </td>
                  </tr>
                ) : (
                  endpoints.map((ep) => (
                    <tr key={ep.endpoint_id}>
                      <td className="mono">
                        <button
                          type="button"
                          onClick={() => {
                            onSelectEndpoint(ep.endpoint_id);
                            onNavigate("observability");
                          }}
                        >
                          {ep.endpoint_id}
                        </button>
                      </td>
                      <td className="mono">
                        {ep.method} {ep.path_template}
                      </td>
                      <td>{ep.service_name}</td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>

        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">Runtime Health &amp; Recovery Signals</h2>
            <button type="button" onClick={() => onNavigate("adapters")}>
              Recovery Wizard
            </button>
          </div>
          <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            <div>
              <div className="row" style={{ justifyContent: "space-between" }}>
                <span className="muted">Adapter Recovery Coverage</span>
                <span className="mono">
                  {activeAdapters.length} active / {adapters.length} total
                </span>
              </div>
              <div className="adapter-bar" aria-label="Adapter lifecycle distribution">
                {adapters.length > 0 && (
                  <>
                    <div
                      style={{
                        width: `${(activeAdapters.length / adapters.length) * 100}%`,
                        background: "#22C55E"
                      }}
                    />
                    <div
                      style={{
                        width: `${(pendingAdapters.length / adapters.length) * 100}%`,
                        background: "#F07836"
                      }}
                    />
                  </>
                )}
              </div>
            </div>

            {simServices.map((sim) => {
              const drifted = sim.reachable && sim.active_scenario !== "baseline";
              return (
                <div
                  key={sim.service_id}
                  className="row"
                  style={{ justifyContent: "space-between" }}
                >
                  <span>{sim.name || sim.service_id}</span>
                  <StatusBadge
                    status={
                      !sim.reachable
                        ? "OFFLINE"
                        : drifted
                        ? `DRIFT: ${sim.active_scenario}`
                        : "BASELINE"
                    }
                  />
                </div>
              );
            })}

            {overview && (
              <div className="row" style={{ justifyContent: "space-between", marginTop: 4 }}>
                <span className="muted">Pending / Dead-Letter Outbox</span>
                <span className="mono">
                  {overview.pending_outbox_count} / {overview.dead_letter_count}
                </span>
              </div>
            )}
          </div>
        </div>
      </div>
    </>
  );
}
