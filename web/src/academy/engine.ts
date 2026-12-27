import { NavId } from "../types";

export const ACADEMY_STORAGE_KEY = "arx.academy.v2";
export const ACADEMY_SCHEMA_VERSION = 2;

export interface AcademyStateContext {
  endpointsCount: number;
  observationsCount: number;
  hasFingerprintSaved: boolean;
  nodesCount: number;
  edgesCount: number;
  hasActiveDriftSim: boolean;
  hasDiffReport: boolean;
  impactRunsCount: number;
  hasActiveAdapter: boolean;
  visitedAudit: boolean;
  auditEntriesCount: number;
}

export interface AcademyMissionTarget {
  nav: NavId;
  tourTarget: string;
}

export interface AcademyMission {
  id: number;
  title: string;
  objective: string;
  whatToDo: string;
  whyItMatters: string;
  expectedResult: string;
  errorGuidance: string;
  resolveTarget: (ctx: AcademyStateContext) => AcademyMissionTarget;
  isSatisfied: (ctx: AcademyStateContext) => boolean;
}

export interface PersistedAcademyState {
  version: number;
  dismissedWelcome: boolean;
  active: boolean;
  stepIndex: number;
  completedIds: number[];
  skippedIds: number[];
}

export const ACADEMY_MISSIONS: AcademyMission[] = [
  {
    id: 1,
    title: "Observe an API",
    objective: "Register or select an upstream endpoint and execute a real HTTP observation.",
    whatToDo:
      "If no endpoint exists yet, fill in 'Register Upstream Endpoint' first; then click 'Observe Now'.",
    whyItMatters:
      "APIResilience-X never guesses behaviour from static specs — it learns from live HTTP responses.",
    expectedResult: "A new observation row appears with HTTP status, outcome, and latency.",
    errorGuidance:
      "If Observe fails, verify local simulators are ONLINE in Simulator Management or check the Base URL.",
    resolveTarget: (ctx) => ({
      nav: "observability",
      tourTarget: ctx.endpointsCount === 0 ? "register-endpoint" : "observe-now"
    }),
    isSatisfied: (ctx) => ctx.endpointsCount > 0 && ctx.observationsCount > 0
  },
  {
    id: 2,
    title: "Learn its Behaviour",
    objective: "Save a statistical behavioural fingerprint from healthy observations.",
    whatToDo: "Click 'Save Baseline Fingerprint' to record schema, quantiles, and latency.",
    whyItMatters:
      "A statistical baseline lets the engine distinguish real breaking changes from normal ephemeral noise.",
    expectedResult: "Baseline fingerprint is persisted in SQLite for future drift comparisons.",
    errorGuidance:
      "Save Baseline requires at least one stored observation for the selected endpoint.",
    resolveTarget: () => ({
      nav: "drift",
      tourTarget: "save-fingerprint"
    }),
    isSatisfied: (ctx) => ctx.hasFingerprintSaved
  },
  {
    id: 3,
    title: "Map Dependencies",
    objective: "Create application/service nodes and a directed dependency edge.",
    whatToDo:
      "Add at least two nodes and one directed edge below to see them in the interactive topology.",
    whyItMatters:
      "Knowing which internal services and workflows read each JSON field enables exact blast-radius analysis.",
    expectedResult: "Nodes and directed edges appear in the SVG topology canvas.",
    errorGuidance:
      "Add two distinct nodes first before creating an edge (self-loops are blocked).",
    resolveTarget: () => ({
      nav: "topology",
      tourTarget: "topology-canvas"
    }),
    isSatisfied: (ctx) => ctx.nodesCount >= 2 && ctx.edgesCount >= 1
  },
  {
    id: 4,
    title: "Introduce API Drift",
    objective: "Activate an undocumented change scenario on a simulated upstream API.",
    whatToDo:
      "Select 'rename_display_name' on Customer API and click 'Activate' to introduce drift.",
    whyItMatters:
      "Simulating a real upstream breaking change lets you test detection and recovery safely.",
    expectedResult: "Customer API active scenario badge changes from BASELINE to rename_display_name.",
    errorGuidance:
      "If simulators show OFFLINE, start them with 'arx sim start' and click Refresh.",
    resolveTarget: () => ({
      nav: "simulator",
      tourTarget: "sim-controls"
    }),
    isSatisfied: (ctx) => ctx.hasActiveDriftSim
  },
  {
    id: 5,
    title: "Detect and Understand Drift",
    objective: "Detect drift against the baseline and calculate downstream dependency impact.",
    whatToDo:
      "Observe the changed API if needed, click 'Run Drift Diff', then run 'Analyze Dependency Impact'.",
    whyItMatters:
      "Drift intelligence classifies the change while Impact Analysis pinpoints every unprotected consumer.",
    expectedResult:
      "Drift report shows SOFT_BREAKING/HARD_BREAKING and Impact Analysis lists affected nodes.",
    errorGuidance:
      "Ensure a baseline fingerprint is saved (Mission 2) and a fresh observation was captured after drift.",
    resolveTarget: (ctx) =>
      ctx.hasDiffReport
        ? { nav: "impact", tourTarget: "analyze-impact" }
        : { nav: "drift", tourTarget: "run-drift-diff" },
    isSatisfied: (ctx) => ctx.hasDiffReport && ctx.impactRunsCount > 0
  },
  {
    id: 6,
    title: "Recover Safely",
    objective: "Follow the 6-stage Recovery Wizard to validate, regress, approve, and activate an adapter.",
    whatToDo:
      "Use the Recovery Wizard above: review the drift, Propose, Validate, Run Regression, Confirm Approval, and Activate + Verify.",
    whyItMatters:
      "Adapters are pure-data TransformOps verified by SHA-256 and regression gates — human approval is mandatory.",
    expectedResult:
      "Recovery Wizard displays 'Your API compatibility issue has been recovered.' with ACTIVE status.",
    errorGuidance:
      "Approve requires a passing regression run; unsafe/lossy drift is intentionally rejected.",
    resolveTarget: () => ({
      nav: "adapters",
      tourTarget: "recovery-wizard"
    }),
    isSatisfied: (ctx) => ctx.hasActiveAdapter
  },
  {
    id: 7,
    title: "Verify Trust",
    objective: "Inspect tamper-evident audit evidence and transactional outbox delivery.",
    whatToDo:
      "Review the hash-chained audit log entries and verify the chain status in the top bar.",
    whyItMatters:
      "Every observation, approval, and activation is permanently attributable and tamper-evident.",
    expectedResult: "Audit chain shows VERIFIED with sequential hashes and delivered outbox events.",
    errorGuidance: "If the audit chain reports BROKEN, inspect recent entries for tampering.",
    resolveTarget: () => ({
      nav: "audit",
      tourTarget: "audit-log"
    }),
    isSatisfied: (ctx) => ctx.visitedAudit && ctx.auditEntriesCount > 0
  }
];

export function defaultAcademyState(): PersistedAcademyState {
  return {
    version: ACADEMY_SCHEMA_VERSION,
    dismissedWelcome: false,
    active: false,
    stepIndex: 0,
    completedIds: [],
    skippedIds: []
  };
}

function sanitizeIdList(raw: unknown): number[] {
  if (!Array.isArray(raw)) return [];
  const maxId = ACADEMY_MISSIONS.length;
  return Array.from(
    new Set(
      raw.filter((v): v is number => typeof v === "number" && Number.isInteger(v) && v >= 1 && v <= maxId)
    )
  ).sort((a, b) => a - b);
}

export function parsePersistedAcademyState(raw: string | null): PersistedAcademyState {
  if (!raw) return defaultAcademyState();
  try {
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object") return defaultAcademyState();
    const version = Number(parsed.version);
    if (version !== ACADEMY_SCHEMA_VERSION && version !== 1) {
      return defaultAcademyState();
    }
    const maxIdx = ACADEMY_MISSIONS.length - 1;
    const rawIdx = typeof parsed.stepIndex === "number" && Number.isInteger(parsed.stepIndex)
      ? parsed.stepIndex
      : 0;
    const stepIndex = Math.max(0, Math.min(maxIdx, rawIdx));
    return {
      version: ACADEMY_SCHEMA_VERSION,
      dismissedWelcome: Boolean(parsed.dismissedWelcome),
      active: Boolean(parsed.active),
      stepIndex,
      completedIds: sanitizeIdList(parsed.completedIds),
      skippedIds: sanitizeIdList(parsed.skippedIds)
    };
  } catch {
    return defaultAcademyState();
  }
}

export function isMissionComplete(
  mission: AcademyMission,
  state: PersistedAcademyState,
  ctx: AcademyStateContext
): boolean {
  return state.completedIds.includes(mission.id) || mission.isSatisfied(ctx);
}

export function canAdvanceMission(
  state: PersistedAcademyState,
  ctx: AcademyStateContext
): boolean {
  const mission = ACADEMY_MISSIONS[state.stepIndex];
  if (!mission) return false;
  return isMissionComplete(mission, state, ctx) && state.stepIndex < ACADEMY_MISSIONS.length - 1;
}

export function reconcileAcademyState(
  state: PersistedAcademyState,
  ctx: AcademyStateContext
): PersistedAcademyState {
  const satisfiedIds = ACADEMY_MISSIONS.filter((m) => m.isSatisfied(ctx)).map((m) => m.id);
  const merged = Array.from(new Set([...state.completedIds, ...satisfiedIds])).sort((a, b) => a - b);
  const skippedIds = state.skippedIds.filter((id) => !merged.includes(id));
  if (
    merged.length === state.completedIds.length &&
    skippedIds.length === state.skippedIds.length
  ) {
    return state;
  }
  return { ...state, completedIds: merged, skippedIds };
}

export function advanceAcademyStep(
  state: PersistedAcademyState,
  ctx: AcademyStateContext
): PersistedAcademyState {
  if (!canAdvanceMission(state, ctx)) return state;
  return { ...state, stepIndex: state.stepIndex + 1 };
}

export function backAcademyStep(state: PersistedAcademyState): PersistedAcademyState {
  if (state.stepIndex <= 0) return state;
  return { ...state, stepIndex: state.stepIndex - 1 };
}

export function skipAcademyStep(state: PersistedAcademyState): PersistedAcademyState {
  const mission = ACADEMY_MISSIONS[state.stepIndex];
  if (!mission) return state;
  const skippedIds = state.completedIds.includes(mission.id)
    ? state.skippedIds
    : Array.from(new Set([...state.skippedIds, mission.id])).sort((a, b) => a - b);
  if (state.stepIndex >= ACADEMY_MISSIONS.length - 1) {
    return { ...state, skippedIds, active: false };
  }
  return { ...state, skippedIds, stepIndex: state.stepIndex + 1 };
}

export function restartAcademy(): PersistedAcademyState {
  return {
    version: ACADEMY_SCHEMA_VERSION,
    dismissedWelcome: true,
    active: true,
    stepIndex: 0,
    completedIds: [],
    skippedIds: []
  };
}
