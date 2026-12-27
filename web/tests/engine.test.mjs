import assert from "node:assert/strict";
import test from "node:test";
import {
  ACADEMY_MISSIONS,
  ACADEMY_SCHEMA_VERSION,
  advanceAcademyStep,
  backAcademyStep,
  canAdvanceMission,
  defaultAcademyState,
  parsePersistedAcademyState,
  reconcileAcademyState,
  restartAcademy,
  skipAcademyStep
} from "../node_modules/.cache/academy-test/academy/engine.js";

function emptyContext() {
  return {
    endpointsCount: 0,
    observationsCount: 0,
    hasFingerprintSaved: false,
    nodesCount: 0,
    edgesCount: 0,
    hasActiveDriftSim: false,
    hasDiffReport: false,
    impactRunsCount: 0,
    hasActiveAdapter: false,
    visitedAudit: false,
    auditEntriesCount: 0
  };
}

test("missions are ordered 1..7 and dynamically resolve targets", () => {
  assert.equal(ACADEMY_MISSIONS.length, 7);
  assert.deepEqual(
    ACADEMY_MISSIONS.map((m) => m.id),
    [1, 2, 3, 4, 5, 6, 7]
  );

  const ctx0 = emptyContext();
  assert.equal(ACADEMY_MISSIONS[0].resolveTarget(ctx0).tourTarget, "register-endpoint");

  const ctxWithEp = { ...ctx0, endpointsCount: 1 };
  assert.equal(ACADEMY_MISSIONS[0].resolveTarget(ctxWithEp).tourTarget, "observe-now");

  // Mission 5 guides to run-drift-diff first, then analyze-impact
  assert.equal(ACADEMY_MISSIONS[4].resolveTarget(ctxWithEp).tourTarget, "run-drift-diff");
  assert.equal(
    ACADEMY_MISSIONS[4].resolveTarget({ ...ctxWithEp, hasDiffReport: true }).tourTarget,
    "analyze-impact"
  );
});

test("Next cannot bypass required backend actions or failed API calls", () => {
  const ctx = emptyContext();
  const state = { ...defaultAcademyState(), active: true, dismissedWelcome: true };

  // Failed observe leaves observationsCount = 0 -> Next must stay blocked
  assert.equal(canAdvanceMission(state, ctx), false);
  const blocked = advanceAcademyStep(state, ctx);
  assert.equal(blocked.stepIndex, 0);

  // Real observation succeeds -> Next unlocks
  const observedCtx = { ...ctx, endpointsCount: 1, observationsCount: 1 };
  assert.equal(canAdvanceMission(state, observedCtx), true);
  const next = advanceAcademyStep(state, observedCtx);
  assert.equal(next.stepIndex, 1);
});

test("Back, Skip, and Restart behave deterministically without faking completion", () => {
  const ctx = emptyContext();
  let state = { ...defaultAcademyState(), active: true, dismissedWelcome: true };

  // Skip advances without marking Mission 1 complete
  state = skipAcademyStep(state);
  assert.equal(state.stepIndex, 1);
  assert.deepEqual(state.completedIds, []);
  assert.deepEqual(state.skippedIds, [1]);

  // Back returns to Mission 1
  state = backAcademyStep(state);
  assert.equal(state.stepIndex, 0);

  // Restart clears completed and skipped IDs
  state = { ...state, completedIds: [1, 2], stepIndex: 3 };
  const restarted = restartAcademy();
  assert.equal(restarted.active, true);
  assert.equal(restarted.stepIndex, 0);
  assert.deepEqual(restarted.completedIds, []);
  assert.deepEqual(restarted.skippedIds, []);
  assert.equal(canAdvanceMission(restarted, ctx), false);
});

test("corrupt, outdated, or out-of-bounds localStorage data recovers safely", () => {
  assert.deepEqual(parsePersistedAcademyState(null), defaultAcademyState());
  assert.deepEqual(parsePersistedAcademyState("{not valid json"), defaultAcademyState());
  assert.deepEqual(
    parsePersistedAcademyState(JSON.stringify({ version: 99, stepIndex: 3 })),
    defaultAcademyState()
  );

  const recovered = parsePersistedAcademyState(
    JSON.stringify({
      version: ACADEMY_SCHEMA_VERSION,
      dismissedWelcome: true,
      active: true,
      stepIndex: 999,
      completedIds: [1, "bad", 99, 3, 1],
      skippedIds: [2, -1]
    })
  );
  assert.equal(recovered.stepIndex, 6);
  assert.deepEqual(recovered.completedIds, [1, 3]);
  assert.deepEqual(recovered.skippedIds, [2]);
});

test("Mission 6 enforces human approval/activation boundary and reconcile updates real state", () => {
  const baseCtx = {
    ...emptyContext(),
    endpointsCount: 1,
    observationsCount: 2,
    hasFingerprintSaved: true,
    nodesCount: 2,
    edgesCount: 1,
    hasActiveDriftSim: true,
    hasDiffReport: true,
    impactRunsCount: 1,
    hasActiveAdapter: false
  };

  const state = { ...defaultAcademyState(), active: true, stepIndex: 5 };
  // Adapter not yet approved/activated -> Mission 6 incomplete
  assert.equal(ACADEMY_MISSIONS[5].isSatisfied(baseCtx), false);
  const reconciledBefore = reconcileAcademyState(state, baseCtx);
  assert.equal(reconciledBefore.completedIds.includes(6), false);

  // After explicit approval + activation -> Mission 6 satisfied
  const activeCtx = { ...baseCtx, hasActiveAdapter: true };
  assert.equal(ACADEMY_MISSIONS[5].isSatisfied(activeCtx), true);
  const reconciledAfter = reconcileAcademyState(state, activeCtx);
  assert.equal(reconciledAfter.completedIds.includes(6), true);
});
