import { useState } from "react";
import { apiJson } from "../api";
import {
  RECOVERY_STAGES,
  canAdvanceRecoveryStage,
  describeTransformOps,
  friendlyLifecycleLabel,
  hasPassingRegression,
  isActiveState,
  isApprovedState,
  isValidatedState
} from "../academy/recoveryWizard";
import { StatusBadge } from "./StatusBadge";
import { NavId, PendingConfirm, RunActionFn } from "../types";

interface RecoveryWizardProps {
  selectedEp: string;
  adapters: any[];
  diffReport: any | null;
  latestObs: any | null;
  latestObsJson: any | null;
  actor: string;
  onActorChange: (actor: string) => void;
  schemaText: string;
  onSchemaChange: (s: string) => void;
  applyResult: any | null;
  onApplyResult: (res: any) => void;
  busy: boolean;
  runAction: RunActionFn;
  onRequestConfirm: (c: PendingConfirm) => void;
  onNavigate: (id: NavId) => void;
}

function explainRejectionInPlainEnglish(errMsg: string): {
  summary: string;
  missingEvidence: string;
} {
  if (errMsg.includes("MISSING_FIELD_NO_SAFE_DEFAULT")) {
    return {
      summary:
        "No safe adapter could be proposed because the required field appears missing rather than proven to be renamed.",
      missingEvidence:
        "Either the upstream API removed a required field without a replacement (unsafe to guess), or your saved baseline fingerprint already contained mixed baseline + drifted observations. Reset simulators to baseline, observe once, re-save the baseline fingerprint, then activate drift and observe again."
    };
  }
  if (errMsg.includes("UNSAFE_AUTH_BOUNDARY") || errMsg.includes("UNSAFE_FINANCIAL")) {
    return {
      summary:
        "Automatic recovery is blocked because this change affects authentication or financial scale.",
      missingEvidence: "Security-sensitive and financial changes require manual code updates."
    };
  }
  return {
    summary: errMsg,
    missingEvidence: "Inspect Drift Intelligence to verify a breaking/rename finding exists."
  };
}

export function RecoveryWizard({
  selectedEp,
  adapters,
  diffReport,
  latestObs,
  latestObsJson,
  actor,
  onActorChange,
  schemaText,
  onSchemaChange,
  applyResult,
  onApplyResult,
  busy,
  runAction,
  onRequestConfirm,
  onNavigate
}: RecoveryWizardProps) {
  const [stage, setStage] = useState<1 | 2 | 3 | 4 | 5 | 6>(1);
  const [lastStageError, setLastStageError] = useState<string | null>(null);

  const epAdapters = adapters.filter(
    (a) => !selectedEp || a.proposal?.spec?.endpoint_id === selectedEp
  );
  const activeEntry = epAdapters[0] ?? null;
  const proposal = activeEntry?.proposal ?? null;
  const regressions: any[] = activeEntry?.regressions ?? [];
  const latestReg = regressions[0] ?? null;

  const meta = RECOVERY_STAGES[stage - 1];
  const translations = describeTransformOps(proposal?.spec?.transform_ops);
  const stageSatisfied = canAdvanceRecoveryStage(stage, proposal, regressions, applyResult);
  const lc = String(proposal?.lifecycle_state || "").toUpperCase();
  const isBlocked = lc === "REJECTED" || lc === "ROLLED_BACK";

  async function runWizardAction(label: string, fn: () => Promise<void>) {
    setLastStageError(null);
    await runAction(label, async () => {
      try {
        await fn();
      } catch (err: any) {
        setLastStageError(err?.message || `${label} failed`);
        throw err;
      }
    });
  }

  const actualBackendSummary = (() => {
    switch (stage) {
      case 1:
        return diffReport
          ? `${diffReport.verdict.classification} (${diffReport.summary})`
          : "No drift diff loaded yet — review latest observed payload or run Drift Diff.";
      case 2:
        return proposal
          ? `${friendlyLifecycleLabel(proposal.lifecycle_state)} · ${translations.join(", ") || "no ops"}`
          : "No adapter proposal created yet for this endpoint.";
      case 3:
        return proposal
          ? `${friendlyLifecycleLabel(proposal.lifecycle_state)} (validation=${proposal.spec.validation_status})`
          : "Propose an adapter in Stage 2 first.";
      case 4:
        return latestReg
          ? `${latestReg.passed ? "Regression Passed" : "Regression Failed"} (${latestReg.passed_cases}/${latestReg.total_cases} cases)`
          : "Regression tests have not been executed yet.";
      case 5:
        return proposal
          ? `${friendlyLifecycleLabel(proposal.lifecycle_state)}${isApprovedState(proposal) ? "" : " — awaiting explicit human confirmation"}`
          : "No proposal available.";
      case 6:
        return isActiveState(proposal)
          ? applyResult?.recovered
            ? "Active: adapter is activated · Live recovery verified."
            : "Active: adapter is activated · Click 'Verify Live Recovery' to confirm output."
          : friendlyLifecycleLabel(proposal?.lifecycle_state);
    }
  })();

  const recoveredOk = isActiveState(proposal) && Boolean(applyResult?.recovered);

  return (
    <section className="panel" data-tour="recovery-wizard" aria-label="Guided Adapter Recovery Wizard">
      <div className="panel-header">
        <div>
          <h2 className="panel-title">
            Recovery Wizard · Step {stage} of {RECOVERY_STAGES.length}
          </h2>
          <div style={{ fontWeight: 700, fontSize: 16, marginTop: 2 }}>{meta.heading}</div>
        </div>
        <StatusBadge status={friendlyLifecycleLabel(proposal?.lifecycle_state)} />
      </div>

      {/* 6-Stage Stepper */}
      <div className="wizard-stepper" role="tablist" aria-label="Adapter recovery stages">
        {RECOVERY_STAGES.map((s) => {
          const done = canAdvanceRecoveryStage(s.id, proposal, regressions, applyResult);
          const current = s.id === stage;
          return (
            <button
              key={s.id}
              type="button"
              role="tab"
              aria-selected={current}
              className={`wizard-step ${current ? "current" : done ? "done" : ""}`}
              onClick={() => setStage(s.id)}
            >
              <span className="mono">{s.id}.</span> {s.shortLabel}
            </button>
          );
        })}
      </div>

      {/* Plain-English Guidance */}
      <div className="wizard-body">
        <p className="wizard-lead">{meta.explanation}</p>
        <div className="wizard-grid">
          <div className="wizard-info-card">
            <div className="wizard-card-label">What the system does &amp; why it matters</div>
            <div>{meta.systemDoing}</div>
            <div className="muted" style={{ marginTop: 6 }}>
              {meta.whyItMatters}
            </div>
          </div>
          <div className="wizard-action-card">
            <div className="wizard-card-label">Your next action</div>
            <div style={{ color: "var(--text-primary)", fontWeight: 500 }}>{meta.userMustDo}</div>
            <div className="muted" style={{ marginTop: 6 }}>
              <strong>Expected result:</strong> {meta.expectedResult}
            </div>
          </div>
        </div>

        <div className="banner info" style={{ marginTop: 12, marginBottom: 12 }}>
          <strong>Current backend status:</strong> {actualBackendSummary}
        </div>

        {isBlocked && (
          <div className="banner err" style={{ marginBottom: 12 }}>
            This adapter is {friendlyLifecycleLabel(proposal?.lifecycle_state)}. Propose a new
            adapter after resolving the blocking issue.
          </div>
        )}

        {lastStageError && (() => {
          const friendly = explainRejectionInPlainEnglish(lastStageError);
          return (
            <div className="banner err" style={{ marginBottom: 12 }}>
              <div style={{ fontWeight: 700, marginBottom: 4 }}>{friendly.summary}</div>
              <div style={{ marginBottom: 8 }}>{friendly.missingEvidence}</div>
              <div className="mono muted" style={{ fontSize: 12, marginBottom: 8 }}>
                Backend detail: {lastStageError}
              </div>
              <div className="row">
                <button type="button" onClick={() => onNavigate("drift")}>
                  Go to Drift Intelligence
                </button>
                <button type="button" onClick={() => onNavigate("observability")}>
                  Go to API Observability
                </button>
                <button type="button" onClick={() => onNavigate("simulator")}>
                  Go to Simulator Management
                </button>
              </div>
            </div>
          );
        })()}

        {/* Stage-Specific Interactive Controls */}
        {stage === 1 && (() => {
          let requiredFields: string[] = ["id", "name", "email"];
          try {
            const parsed = JSON.parse(schemaText);
            if (Array.isArray(parsed?.required)) {
              requiredFields = parsed.required.map(String);
            }
          } catch {
            // Keep fallback required fields if user is mid-edit on schemaText
          }
          const observedKeys =
            latestObsJson && typeof latestObsJson === "object" && !Array.isArray(latestObsJson)
              ? Object.keys(latestObsJson)
              : [];
          const missingRequired = observedKeys.length
            ? requiredFields.filter((f) => !observedKeys.includes(f))
            : [];
          const extraObserved = observedKeys.length
            ? observedKeys.filter((k) => !requiredFields.includes(k))
            : [];
          const findings: any[] = Array.isArray(diffReport?.findings) ? diffReport.findings : [];

          return (
            <div style={{ marginTop: 10 }}>
              {(missingRequired.length > 0 || extraObserved.length > 0 || findings.length > 0) && (
                <div className="wizard-info-card" style={{ marginBottom: 12 }}>
                  <div className="wizard-card-label">Detected Field Changes</div>
                  {findings.length > 0 ? (
                    <ul className="wizard-checklist" style={{ marginBottom: 6 }}>
                      {findings.slice(0, 4).map((f: any, idx: number) => (
                        <li key={idx}>
                          <strong className="mono">{f.field_path || f.kind}</strong>:{" "}
                          {f.explanation || f.kind}
                        </li>
                      ))}
                    </ul>
                  ) : (
                    <div className="muted" style={{ marginBottom: 6 }}>
                      Comparing your Consumer Contract required fields against the latest live
                      response:
                    </div>
                  )}
                  <div className="wizard-field-pills">
                    {missingRequired.map((f) => (
                      <span key={`miss-${f}`} className="badge bad">
                        Missing expected field: {f}
                      </span>
                    ))}
                    {extraObserved.map((k) => (
                      <span key={`new-${k}`} className="badge info">
                        New upstream field: {k}
                      </span>
                    ))}
                  </div>
                </div>
              )}

              <div className="grid-2">
                <div>
                  <div className="mono muted" style={{ marginBottom: 6 }}>
                    Expected Consumer Shape (Example Contract):
                  </div>
                  <pre>
                    {JSON.stringify(
                      { id: "usr_1", name: "Ada Lovelace", email: "ada@example.com" },
                      null,
                      2
                    )}
                  </pre>
                </div>
                <div>
                  <div className="mono muted" style={{ marginBottom: 6 }}>
                    Latest Observed Upstream Response (Live):
                  </div>
                  <pre>
                    {latestObsJson
                      ? JSON.stringify(latestObsJson, null, 2)
                      : latestObs
                      ? `Status ${latestObs.status_code ?? "error"} (no JSON body)`
                      : "Observe the endpoint first in API Observability to inspect its live response."}
                  </pre>
                </div>
              </div>
            </div>
          );
        })()}

        {stage === 2 && (
          <div style={{ marginTop: 10 }}>
            <div className="row" style={{ marginBottom: 12 }}>
              <button
                type="button"
                className="primary"
                disabled={busy || !selectedEp}
                onClick={() =>
                  runWizardAction("Propose Adapter", async () => {
                    await apiJson("/api/adapters/propose", {
                      method: "POST",
                      body: JSON.stringify({ endpoint_id: selectedEp, limit: 1 })
                    });
                  })
                }
              >
                Propose Adapter
              </button>
              {!diffReport && (
                <button type="button" onClick={() => onNavigate("drift")}>
                  Open Drift Intelligence
                </button>
              )}
            </div>

            {proposal ? (
              <div className="wizard-info-card" style={{ marginBottom: 10 }}>
                <div className="wizard-card-label">Proposed Compatibility Rule</div>
                <div className="row" style={{ marginTop: 6, marginBottom: 8 }}>
                  {translations.map((t, idx) => (
                    <span key={idx} className="badge info">
                      {t}
                    </span>
                  ))}
                  <span className="badge ok">Safety Tier: {proposal.safety_class}</span>
                  <span className="mono muted" style={{ fontSize: 12 }}>
                    ID: {proposal.spec.adapter_id} (v{proposal.version})
                  </span>
                </div>
                <div className="muted">
                  This rule translates the new upstream field back into the shape your existing
                  consumers expect without executing any custom code.
                </div>
                <details style={{ marginTop: 10 }}>
                  <summary className="mono muted" style={{ cursor: "pointer", fontSize: 12.5 }}>
                    Technical details (TransformOp AST &amp; SHA-256)
                  </summary>
                  <pre style={{ marginTop: 8 }}>
                    {JSON.stringify(
                      {
                        adapter_id: proposal.spec.adapter_id,
                        safety_class: proposal.safety_class,
                        artifact_sha256: proposal.spec.artifact_sha256,
                        transform_ops: proposal.spec.transform_ops
                      },
                      null,
                      2
                    )}
                  </pre>
                </details>
              </div>
            ) : (
              <div className="wizard-info-card">
                <div className="wizard-card-label">No Proposal Created Yet</div>
                <div>
                  Click <strong>Propose Adapter</strong> above to analyze the latest drift report
                  for <span className="mono">{selectedEp || "your selected endpoint"}</span> and
                  synthesize a safe compatibility mapping.
                </div>
              </div>
            )}
          </div>
        )}

        {stage === 3 && (
          <div style={{ marginTop: 10 }}>
            <div className="wizard-info-card" style={{ marginBottom: 12 }}>
              <div className="wizard-card-label">What Safety Validation Verifies</div>
              <ul className="wizard-checklist" style={{ marginBottom: 0 }}>
                <li>
                  <strong>Pure-data AST only:</strong> confirms operations are bounded, deterministic{" "}
                  <span className="mono">TransformOp</span> steps (no scripts or shell calls).
                </li>
                <li>
                  <strong>SHA-256 integrity seal:</strong> recomputes the canonical digest to prove
                  the adapter was not modified after synthesis.
                </li>
                <li>
                  <strong>Domain safety boundaries:</strong> blocks unsafe auth, financial, or
                  ambiguous lossy field changes.
                </li>
              </ul>
            </div>
            <button
              type="button"
              className="primary"
              disabled={busy || !proposal || isBlocked}
              onClick={() =>
                runWizardAction("Validate AST", async () => {
                  await apiJson(`/api/adapters/${proposal.spec.adapter_id}/validate`, {
                    method: "POST"
                  });
                })
              }
            >
              Validate Adapter Safety
            </button>
          </div>
        )}

        {stage === 4 && (
          <div style={{ marginTop: 10 }}>
            <div className="wizard-info-card" style={{ marginBottom: 12 }}>
              <div className="wizard-card-label">Consumer Contract (JSON Schema)</div>
              <div className="muted" style={{ marginBottom: 8 }}>
                This schema defines the required fields your application expects. Every regression
                fixture must pass this contract after applying the adapter.
              </div>
              <input
                id="wizard-schema"
                aria-label="Consumer JSON Schema"
                style={{ width: "100%" }}
                value={schemaText}
                onChange={(e) => onSchemaChange(e.target.value)}
              />
            </div>
            <button
              type="button"
              className="primary"
              disabled={busy || !proposal || !isValidatedState(proposal) || isBlocked}
              onClick={() =>
                runWizardAction("Run Regression", async () => {
                  await apiJson(`/api/adapters/${proposal.spec.adapter_id}/regress`, {
                    method: "POST",
                    body: JSON.stringify({ schema: JSON.parse(schemaText) })
                  });
                })
              }
            >
              Run Regression Tests
            </button>
          </div>
        )}

        {stage === 5 && (
          <div style={{ marginTop: 10 }}>
            <div className="wizard-info-card" style={{ marginBottom: 12 }}>
              <div className="wizard-card-label">Pre-Approval Safety Checklist</div>
              <div className="row" style={{ marginTop: 8 }}>
                <span className={isValidatedState(proposal) ? "badge ok" : "badge bad"}>
                  Safety: {isValidatedState(proposal) ? "PASSED" : "REQUIRED"}
                </span>
                <span className={hasPassingRegression(proposal, regressions) ? "badge ok" : "badge bad"}>
                  Regression:{" "}
                  {latestReg
                    ? `${latestReg.passed ? "PASSED" : "FAILED"} (${latestReg.passed_cases}/${latestReg.total_cases})`
                    : "REQUIRED"}
                </span>
                {translations.length > 0 && (
                  <span className="badge info">Mapping: {translations.join(", ")}</span>
                )}
              </div>
            </div>
            <div className="row">
              <label className="mono muted" htmlFor="wizard-actor">
                Operator Actor:
              </label>
              <input
                id="wizard-actor"
                value={actor}
                onChange={(e) => onActorChange(e.target.value)}
              />
              <button
                type="button"
                className="primary"
                disabled={
                  busy ||
                  !proposal ||
                  !isValidatedState(proposal) ||
                  !hasPassingRegression(proposal, regressions) ||
                  isApprovedState(proposal) ||
                  isBlocked
                }
                onClick={() =>
                  onRequestConfirm({
                    title: "Approve Adapter",
                    target: proposal.spec.adapter_id,
                    consequence: `Approves translation (${translations.join(", ") || "AST"}) for ${proposal.spec.endpoint_id}.`,
                    onConfirm: async () => {
                      await apiJson(`/api/adapters/${proposal.spec.adapter_id}/approve`, {
                        method: "POST",
                        body: JSON.stringify({ actor })
                      });
                    }
                  })
                }
              >
                Request Approval
              </button>
            </div>
          </div>
        )}

        {stage === 6 && (
          <div style={{ marginTop: 10 }}>
            <div className="row" style={{ marginBottom: 12 }}>
              <button
                type="button"
                className="primary"
                disabled={busy || !proposal || !isApprovedState(proposal) || isActiveState(proposal)}
                onClick={() =>
                  onRequestConfirm({
                    title: "Activate Adapter",
                    target: proposal.spec.adapter_id,
                    consequence:
                      "Activates this human-approved adapter for live endpoint recovery and impact protection.",
                    onConfirm: async () => {
                      await apiJson(`/api/adapters/${proposal.spec.adapter_id}/activate`, {
                        method: "POST",
                        body: JSON.stringify({ actor })
                      });
                    }
                  })
                }
              >
                Activate Adapter
              </button>
              <button
                type="button"
                className="primary"
                data-tour="verify-recovery"
                disabled={busy || !isActiveState(proposal) || !latestObsJson}
                onClick={() =>
                  runWizardAction("Verify Live Recovery", async () => {
                    const res = await apiJson("/api/adapters/apply", {
                      method: "POST",
                      body: JSON.stringify({ endpoint_id: selectedEp, payload: latestObsJson })
                    });
                    onApplyResult(res);
                  })
                }
              >
                Verify Live Recovery
              </button>
            </div>

            {recoveredOk && (
              <div className="banner ok" style={{ marginTop: 10 }}>
                <div style={{ fontWeight: 700, fontSize: 15, marginBottom: 6 }}>
                  Your API compatibility issue has been recovered.
                </div>
                <div className="mono" style={{ fontSize: 12.5, marginBottom: 10 }}>
                  <div>Original change: {diffReport?.summary || selectedEp}</div>
                  <div>Adapter translation: {translations.join(", ")}</div>
                  <div>Validation: {proposal.spec.validation_status}</div>
                  <div>
                    Regression: {latestReg?.passed_cases}/{latestReg?.total_cases} passed
                  </div>
                  <div>
                    Human approval: {actor} ({friendlyLifecycleLabel(proposal.lifecycle_state)})
                  </div>
                </div>
                <div className="grid-2">
                  <div>
                    <div className="mono muted" style={{ marginBottom: 4 }}>
                      Raw Drifted Upstream:
                    </div>
                    <pre>{JSON.stringify(latestObsJson, null, 2)}</pre>
                  </div>
                  <div>
                    <div className="mono muted" style={{ marginBottom: 4 }}>
                      Recovered Consumer Output:
                    </div>
                    <pre>{JSON.stringify(applyResult.recovered, null, 2)}</pre>
                  </div>
                </div>
              </div>
            )}
          </div>
        )}
      </div>

      {/* Wizard Footer Navigation */}
      <div className="row" style={{ justifyContent: "space-between", marginTop: 12 }}>
        <button
          type="button"
          disabled={stage === 1}
          onClick={() => setStage((s) => Math.max(1, s - 1) as 1 | 2 | 3 | 4 | 5 | 6)}
        >
          Previous Stage
        </button>
        <button
          type="button"
          className="primary"
          disabled={stage === 6 || !stageSatisfied}
          title={
            stageSatisfied
              ? "Proceed to next stage"
              : "Complete this stage's real backend check before continuing"
          }
          onClick={() => setStage((s) => Math.min(6, s + 1) as 1 | 2 | 3 | 4 | 5 | 6)}
        >
          {stage === 1 ? "Continue to Proposal" : "Next Stage"}
        </button>
      </div>
    </section>
  );
}
