import assert from "node:assert/strict";
import test from "node:test";
import {
  RECOVERY_STAGES,
  canAdvanceRecoveryStage,
  describeTransformOps,
  friendlyLifecycleLabel
} from "../node_modules/.cache/academy-test/academy/recoveryWizard.js";

test("recovery wizard has 6 stages and translates TransformOps + lifecycle states clearly", () => {
  assert.equal(RECOVERY_STAGES.length, 6);
  assert.deepEqual(
    describeTransformOps([{ RenameField: { from_pointer: "/display_name", to_pointer: "/name" } }]),
    ["display_name -> name"]
  );
  assert.equal(friendlyLifecycleLabel("PROPOSED"), "Proposed: fix suggested");
  assert.equal(friendlyLifecycleLabel("VALIDATED"), "Validated: safety checks passed");
  assert.equal(friendlyLifecycleLabel("ACTIVE"), "Active: adapter is activated");
  assert.equal(
    friendlyLifecycleLabel("ROLLED_BACK"),
    "Rolled Back: adapter was deactivated/reverted"
  );
});

test("each stage enforces real backend progression and blocks failures", () => {
  // Stage 1 -> 2 always allowed to inspect proposal
  assert.equal(canAdvanceRecoveryStage(1, null, [], null), true);
  // Stage 2 blocked without proposal
  assert.equal(canAdvanceRecoveryStage(2, null, [], null), false);

  const proposed = {
    lifecycle_state: "PROPOSED",
    spec: { validation_status: "PENDING" }
  };
  assert.equal(canAdvanceRecoveryStage(2, proposed, [], null), true);
  // Stage 3 blocked on validation pending/failure
  assert.equal(canAdvanceRecoveryStage(3, proposed, [], null), false);

  const validated = {
    lifecycle_state: "VALIDATED",
    spec: { validation_status: "VALID" }
  };
  assert.equal(canAdvanceRecoveryStage(3, validated, [], null), true);
  // Stage 4 blocked on missing or failed regression
  assert.equal(canAdvanceRecoveryStage(4, validated, [], null), false);
  assert.equal(canAdvanceRecoveryStage(4, validated, [{ passed: false }], null), false);

  // Stage 4 passes on passing regression, Stage 5 still blocked without human approval
  assert.equal(canAdvanceRecoveryStage(4, validated, [{ passed: true }], null), true);
  assert.equal(canAdvanceRecoveryStage(5, validated, [{ passed: true }], null), false);

  const approved = {
    lifecycle_state: "APPROVED",
    spec: { validation_status: "VALID" }
  };
  assert.equal(canAdvanceRecoveryStage(5, approved, [{ passed: true }], null), true);
  // Stage 6 blocked until ACTIVE + verified recovered payload
  assert.equal(canAdvanceRecoveryStage(6, approved, [{ passed: true }], null), false);

  const active = {
    lifecycle_state: "ACTIVE",
    spec: { validation_status: "VALID" }
  };
  assert.equal(canAdvanceRecoveryStage(6, active, [{ passed: true }], null), false);
  assert.equal(
    canAdvanceRecoveryStage(6, active, [{ passed: true }], { recovered: { name: "Ada" } }),
    true
  );

  // Rejected or rolled-back adapters block stages 2..6
  const rejected = { lifecycle_state: "REJECTED", spec: { validation_status: "INVALID" } };
  assert.equal(canAdvanceRecoveryStage(3, rejected, [], null), false);

  // Failed synthesis leaves proposal null -> Stage 2 Next stays strictly blocked
  assert.equal(canAdvanceRecoveryStage(2, null, [], null), false);
});
