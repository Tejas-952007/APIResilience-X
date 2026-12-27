import { useState } from "react";
import { apiJson } from "../api";
import { ConfirmBanner } from "../components/ConfirmBanner";
import { RecoveryWizard } from "../components/RecoveryWizard";
import { StatusBadge } from "../components/StatusBadge";
import { NavId, PendingConfirm, RunActionFn } from "../types";

interface AdaptersViewProps {
  selectedEp: string;
  adapters: any[];
  observations: any[];
  diffReport: any | null;
  actor: string;
  onActorChange: (actor: string) => void;
  busy: boolean;
  runAction: RunActionFn;
  onNavigate: (id: NavId) => void;
}

export function AdaptersView({
  selectedEp,
  adapters,
  observations,
  diffReport,
  actor,
  onActorChange,
  busy,
  runAction,
  onNavigate
}: AdaptersViewProps) {
  const [schemaText, setSchemaText] = useState<string>(
    '{"type":"object","required":["id","name","email"]}'
  );
  const [applyResult, setApplyResult] = useState<any | null>(null);
  const [pendingConfirm, setPendingConfirm] = useState<PendingConfirm | null>(null);
  const [mode, setMode] = useState<"wizard" | "table">("wizard");

  const latestObs = observations[0] ?? null;
  const latestObsJson = latestObs?.body_json ?? null;
  const hasActiveAdapter = adapters.some(
    (a) =>
      (!selectedEp || a.proposal?.spec?.endpoint_id === selectedEp) &&
      String(a.proposal?.lifecycle_state || "").toUpperCase() === "ACTIVE"
  );

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">Adapter &amp; Recovery</h1>
          <p className="page-subtitle">
            Restore API compatibility step-by-step with pure-data adapters, regression gates, and
            human approval.
          </p>
        </div>
        <div className="row">
          {hasActiveAdapter && (
            <button
              type="button"
              className="danger"
              disabled={busy || !selectedEp}
              onClick={() =>
                setPendingConfirm({
                  title: "Rollback Active Adapter",
                  target: selectedEp,
                  consequence:
                    "Deactivates the currently ACTIVE adapter for this endpoint and restores the previous version if present.",
                  danger: true,
                  onConfirm: async () => {
                    await apiJson("/api/adapters/rollback", {
                      method: "POST",
                      body: JSON.stringify({
                        endpoint_id: selectedEp,
                        actor,
                        note: "Console rollback"
                      })
                    });
                  }
                })
              }
            >
              Rollback Active
            </button>
          )}
        </div>
      </div>

      <div className="mode-tabs" role="tablist" aria-label="Adapter recovery view mode">
        <button
          type="button"
          role="tab"
          aria-selected={mode === "wizard"}
          className={`mode-tab ${mode === "wizard" ? "active" : ""}`}
          onClick={() => setMode("wizard")}
        >
          Guided Recovery Wizard
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={mode === "table"}
          className={`mode-tab ${mode === "table" ? "active" : ""}`}
          onClick={() => setMode("table")}
        >
          All Proposals &amp; Manual Table ({adapters.length})
        </button>
      </div>

      <ConfirmBanner
        pendingConfirm={pendingConfirm}
        actor={actor}
        busy={busy}
        onConfirm={(action) => {
          setPendingConfirm(null);
          runAction(action.title, action.onConfirm);
        }}
        onCancel={() => setPendingConfirm(null)}
      />

      {mode === "wizard" ? (
        <RecoveryWizard
          selectedEp={selectedEp}
          adapters={adapters}
          diffReport={diffReport}
          latestObs={latestObs}
          latestObsJson={latestObsJson}
          actor={actor}
          onActorChange={onActorChange}
          schemaText={schemaText}
          onSchemaChange={setSchemaText}
          applyResult={applyResult}
          onApplyResult={setApplyResult}
          busy={busy}
          runAction={runAction}
          onRequestConfirm={setPendingConfirm}
          onNavigate={onNavigate}
        />
      ) : (
        <>
          <div className="panel" data-tour="adapter-workbench">
            <div className="panel-header">
              <h2 className="panel-title">
                Safe Adapter Synthesis &amp; Governance ({adapters.length})
              </h2>
              <div className="row">
                <label className="mono muted" htmlFor="adapter-actor">
                  Actor:
                </label>
                <input
                  id="adapter-actor"
                  value={actor}
                  onChange={(e) => onActorChange(e.target.value)}
                />
                <button
                  type="button"
                  className="primary"
                  disabled={busy || !selectedEp}
                  onClick={() =>
                    runAction("Propose Adapter", async () => {
                      await apiJson("/api/adapters/propose", {
                        method: "POST",
                        body: JSON.stringify({ endpoint_id: selectedEp, limit: 1 })
                      });
                    })
                  }
                >
                  Propose Adapter
                </button>
              </div>
            </div>

        <div style={{ marginBottom: 12 }}>
          <label className="mono muted" htmlFor="consumer-schema" style={{ display: "block", marginBottom: 4 }}>
            Consumer JSON Schema (for Regression Gate):
          </label>
          <input
            id="consumer-schema"
            style={{ width: "100%" }}
            value={schemaText}
            onChange={(e) => setSchemaText(e.target.value)}
          />
        </div>

        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Adapter ID</th>
                <th>Endpoint</th>
                <th>State / Safety</th>
                <th>TransformOps &amp; SHA-256</th>
                <th>Actions</th>
              </tr>
            </thead>
            <tbody>
              {adapters.length === 0 ? (
                <tr>
                  <td colSpan={5} className="mono muted">
                    No adapters proposed yet. Click &apos;Propose Adapter&apos; after detecting
                    drift.
                  </td>
                </tr>
              ) : (
                adapters.map(({ proposal, regressions }) => (
                  <tr key={proposal.spec.adapter_id}>
                    <td className="mono">
                      {proposal.spec.adapter_id} (v{proposal.version})
                    </td>
                    <td className="mono">{proposal.spec.endpoint_id}</td>
                    <td>
                      <div>
                        <StatusBadge status={proposal.lifecycle_state} />
                      </div>
                      <div className="mono muted" style={{ marginTop: 4 }}>
                        {proposal.safety_class} | val={proposal.spec.validation_status}
                      </div>
                      {regressions[0] && (
                        <div className="mono" style={{ marginTop: 4 }}>
                          reg: {regressions[0].passed ? "PASS" : "FAIL"} (
                          {regressions[0].passed_cases}/{regressions[0].total_cases})
                        </div>
                      )}
                    </td>
                    <td className="mono">
                      <div>{JSON.stringify(proposal.spec.transform_ops)}</div>
                      <div className="muted" style={{ marginTop: 4 }}>
                        sha256: {proposal.spec.artifact_sha256}
                      </div>
                    </td>
                    <td>
                      <div className="row">
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() =>
                            runAction("Validate AST", async () => {
                              await apiJson(`/api/adapters/${proposal.spec.adapter_id}/validate`, {
                                method: "POST"
                              });
                            })
                          }
                        >
                          Validate
                        </button>
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() =>
                            runAction("Run Regression", async () => {
                              await apiJson(`/api/adapters/${proposal.spec.adapter_id}/regress`, {
                                method: "POST",
                                body: JSON.stringify({ schema: JSON.parse(schemaText) })
                              });
                            })
                          }
                        >
                          Regress
                        </button>
                        <button
                          type="button"
                          className="primary"
                          disabled={busy}
                          onClick={() =>
                            setPendingConfirm({
                              title: "Approve Adapter",
                              target: proposal.spec.adapter_id,
                              consequence:
                                "Records explicit human approval for this validated & regressed adapter artifact.",
                              onConfirm: async () => {
                                await apiJson(`/api/adapters/${proposal.spec.adapter_id}/approve`, {
                                  method: "POST",
                                  body: JSON.stringify({ actor })
                                });
                              }
                            })
                          }
                        >
                          Approve
                        </button>
                        <button
                          type="button"
                          className="primary"
                          disabled={busy}
                          onClick={() =>
                            setPendingConfirm({
                              title: "Activate Adapter",
                              target: proposal.spec.adapter_id,
                              consequence:
                                "Promotes this approved adapter to ACTIVE for endpoint recovery and impact protection.",
                              onConfirm: async () => {
                                await apiJson(`/api/adapters/${proposal.spec.adapter_id}/activate`, {
                                  method: "POST",
                                  body: JSON.stringify({ actor })
                                });
                              }
                            })
                          }
                        >
                          Activate
                        </button>
                        <button
                          type="button"
                          className="danger"
                          disabled={busy}
                          onClick={() =>
                            setPendingConfirm({
                              title: "Reject Adapter",
                              target: proposal.spec.adapter_id,
                              consequence:
                                "Permanently marks this adapter proposal REJECTED; it can never be activated.",
                              danger: true,
                              onConfirm: async () => {
                                await apiJson(`/api/adapters/${proposal.spec.adapter_id}/reject`, {
                                  method: "POST",
                                  body: JSON.stringify({ actor, note: "Rejected in console" })
                                });
                              }
                            })
                          }
                        >
                          Reject
                        </button>
                      </div>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>

      <div className="panel">
        <div className="panel-header">
          <h2 className="panel-title">Live Recovery Proof (Raw Drifted vs Recovered)</h2>
          <button
            type="button"
            className="primary"
            data-tour="verify-recovery"
            disabled={busy || !selectedEp || !latestObsJson}
            onClick={() =>
              runAction("Apply Active Adapter", async () => {
                const res = await apiJson("/api/adapters/apply", {
                  method: "POST",
                  body: JSON.stringify({ endpoint_id: selectedEp, payload: latestObsJson })
                });
                setApplyResult(res);
              })
            }
          >
            Verify Recovery on Latest Observation
          </button>
        </div>
        <div className="grid-2">
          <div>
            <div className="mono muted" style={{ marginBottom: 6 }}>
              Latest Observed Upstream Payload:
            </div>
            {latestObs && !latestObsJson && (
              <div className="banner err" style={{ marginBottom: 8 }}>
                Latest observation ({latestObs.observation_id}) returned{" "}
                {latestObs.status_code ?? "transport error"} without a JSON body — not falling back
                to stale payloads.
              </div>
            )}
            <pre>{latestObsJson ? JSON.stringify(latestObsJson, null, 2) : "No JSON observation"}</pre>
          </div>
          <div>
            <div className="mono muted" style={{ marginBottom: 6 }}>
              Adapter-Recovered Consumer Payload:
            </div>
            <pre>
              {applyResult
                ? JSON.stringify(applyResult.recovered, null, 2)
                : "Click 'Verify Recovery on Latest Observation'"}
            </pre>
          </div>
        </div>
      </div>
        </>
      )}
    </>
  );
}
