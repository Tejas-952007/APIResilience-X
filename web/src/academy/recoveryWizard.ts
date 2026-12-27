export interface RecoveryStageMeta {
  id: 1 | 2 | 3 | 4 | 5 | 6;
  shortLabel: string;
  heading: string;
  explanation: string;
  whyItMatters: string;
  systemDoing: string;
  userMustDo: string;
  expectedResult: string;
}

export const RECOVERY_STAGES: RecoveryStageMeta[] = [
  {
    id: 1,
    shortLabel: "Problem",
    heading: "Understand the API compatibility problem",
    explanation:
      "An upstream API changed its JSON response shape, so your application may no longer find the fields it expects.",
    whyItMatters:
      "Seeing the exact field mismatch prevents blind fixes and shows why a compatibility translation layer is needed.",
    systemDoing:
      "Compares your consumer contract (required fields) against the latest live API observation and drift report.",
    userMustDo:
      "Check the highlighted field mismatch below, then click 'Continue to Proposal'.",
    expectedResult:
      "You can clearly see which expected field is missing or renamed in the upstream response."
  },
  {
    id: 2,
    shortLabel: "Proposal",
    heading: "Review the proposed adapter",
    explanation:
      "APIResilience-X synthesizes a pure-data translation rule (no executable code) that maps new upstream fields back to what your app expects.",
    whyItMatters:
      "Instead of rushing an emergency code deploy, a data-only adapter restores compatibility safely at runtime.",
    systemDoing:
      "Reads your Drift Report and builds a deterministic TransformOp rule sealed with a SHA-256 integrity hash.",
    userMustDo:
      "Click 'Propose Adapter' to generate a candidate fix, review the translation rule, then click 'Next Stage'.",
    expectedResult:
      "A proposed adapter appears (for example: display_name -> name) with status 'Proposed: fix suggested'."
  },
  {
    id: 3,
    shortLabel: "Safety",
    heading: "Validate adapter safety",
    explanation:
      "Before testing or activating any adapter, the runtime verifies its integrity and blocks unsafe transformations.",
    whyItMatters:
      "Guarantees the adapter cannot execute arbitrary code, tamper with auth or money fields, or silently drop required data.",
    systemDoing:
      "Recomputes the canonical SHA-256 digest of the TransformOp AST and verifies all safety boundaries.",
    userMustDo:
      "Click 'Validate Adapter Safety' and wait for all safety checks to pass.",
    expectedResult:
      "Status updates to 'Validated: safety checks passed'."
  },
  {
    id: 4,
    shortLabel: "Regression",
    heading: "Run regression tests",
    explanation:
      "Regression testing proves that applying this adapter to real observed responses produces valid JSON for your application.",
    whyItMatters:
      "Catches broken schemas or missing fields before a human operator is asked to approve the adapter.",
    systemDoing:
      "Executes the adapter against your Consumer JSON Schema and stored baseline observations.",
    userMustDo:
      "Confirm your Consumer JSON Schema below and click 'Run Regression Tests'.",
    expectedResult:
      "All regression cases pass and status updates to 'Regression Passed: compatibility tests passed'."
  },
  {
    id: 5,
    shortLabel: "Approval",
    heading: "Review and approve the adapter",
    explanation:
      "APIResilience-X never activates an adapter on its own — an operator must review the evidence and explicitly approve.",
    whyItMatters:
      "Keeps a real person in control of production behavior and records a tamper-evident audit trail.",
    systemDoing:
      "Verifies that safety validation and regression tests both passed for the exact artifact SHA-256.",
    userMustDo:
      "Enter your Operator Actor name, review the checklist, click 'Request Approval', and confirm.",
    expectedResult:
      "Status updates to 'Approved: human approved the fix'."
  },
  {
    id: 6,
    shortLabel: "Recovery",
    heading: "Activate and verify recovery",
    explanation:
      "Activating the approved adapter turns on live compatibility translation so you can verify the recovered JSON output.",
    whyItMatters:
      "Proves end-to-end that downstream consumers receive the expected payload again without changing upstream servers.",
    systemDoing:
      "Promotes the approved adapter to ACTIVE and applies it to the latest drifted upstream observation.",
    userMustDo:
      "Click 'Activate Adapter' (and confirm), then click 'Verify Live Recovery' to inspect the output.",
    expectedResult:
      "Status shows 'Active: adapter is activated' and the recovered JSON matches your consumer contract."
  }
];

export function friendlyLifecycleLabel(state?: string | null): string {
  const s = String(state || "").toUpperCase();
  switch (s) {
    case "PROPOSED":
      return "Proposed: fix suggested";
    case "VALIDATING":
      return "Validating: safety checks running";
    case "VALIDATED":
      return "Validated: safety checks passed";
    case "REGRESSION_PASSED":
      return "Regression Passed: compatibility tests passed";
    case "AWAITING_APPROVAL":
      return "Awaiting Approval: human decision required";
    case "APPROVED":
      return "Approved: human approved the fix";
    case "ACTIVE":
      return "Active: adapter is activated";
    case "ROLLED_BACK":
      return "Rolled Back: adapter was deactivated/reverted";
    case "REJECTED":
      return "Rejected: adapter blocked by safety or operator";
    default:
      return state ? String(state) : "Not started";
  }
}

export function describeTransformOps(ops: any[] | undefined | null): string[] {
  if (!Array.isArray(ops) || ops.length === 0) return [];
  return ops.map((op) => {
    if (op && typeof op === "object") {
      if ("RenameField" in op && op.RenameField) {
        const from = String(op.RenameField.from_pointer || op.RenameField.from || "").replace(/^\//, "");
        const to = String(op.RenameField.to_pointer || op.RenameField.to || "").replace(/^\//, "");
        return `${from} -> ${to}`;
      }
      if ("CopyField" in op && op.CopyField) {
        const from = String(op.CopyField.from_pointer || op.CopyField.from || "").replace(/^\//, "");
        const to = String(op.CopyField.to_pointer || op.CopyField.to || "").replace(/^\//, "");
        return `copy ${from} -> ${to}`;
      }
      if ("SetDefault" in op && op.SetDefault) {
        const ptr = String(op.SetDefault.pointer || "").replace(/^\//, "");
        return `default ${ptr} = ${JSON.stringify(op.SetDefault.value)}`;
      }
    }
    return JSON.stringify(op);
  });
}

export function isValidatedState(proposal: any | null): boolean {
  if (!proposal) return false;
  const val = String(proposal.spec?.validation_status || "").toUpperCase();
  const lc = String(proposal.lifecycle_state || "").toUpperCase();
  return (
    val === "VALID" ||
    lc === "VALIDATED" ||
    lc === "REGRESSION_PASSED" ||
    lc === "AWAITING_APPROVAL" ||
    lc === "APPROVED" ||
    lc === "ACTIVE"
  );
}

export function hasPassingRegression(proposal: any | null, regressions: any[]): boolean {
  if (!proposal || !Array.isArray(regressions) || regressions.length === 0) return false;
  const latest = regressions[0];
  return Boolean(latest?.passed);
}

export function isApprovedState(proposal: any | null): boolean {
  if (!proposal) return false;
  const lc = String(proposal.lifecycle_state || "").toUpperCase();
  return lc === "APPROVED" || lc === "ACTIVE";
}

export function isActiveState(proposal: any | null): boolean {
  if (!proposal) return false;
  return String(proposal.lifecycle_state || "").toUpperCase() === "ACTIVE";
}

export function canAdvanceRecoveryStage(
  stage: 1 | 2 | 3 | 4 | 5 | 6,
  proposal: any | null,
  regressions: any[],
  applyResult: any | null
): boolean {
  const lc = String(proposal?.lifecycle_state || "").toUpperCase();
  if (lc === "REJECTED" || lc === "ROLLED_BACK") {
    return stage === 1;
  }
  switch (stage) {
    case 1:
      return true;
    case 2:
      return Boolean(proposal);
    case 3:
      return isValidatedState(proposal);
    case 4:
      return isValidatedState(proposal) && hasPassingRegression(proposal, regressions);
    case 5:
      return isApprovedState(proposal);
    case 6:
      return isActiveState(proposal) && Boolean(applyResult?.recovered);
  }
}
