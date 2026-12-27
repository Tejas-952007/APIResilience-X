import assert from "node:assert/strict";
import test from "node:test";
import {
  MAX_RENDERED_NODES,
  computeConnectedPaths,
  computeTopologyLayout,
  filterTopology,
  findFocusNodeId
} from "../node_modules/.cache/academy-test/topology/graphEngine.js";

function node(id, kind = "SERVICE_MODULE", endpoint_id = null) {
  return { node_id: id, kind, name: id, criticality: "P1", endpoint_id };
}

function edge(id, from, to, field_pointer = "/name", confidence = 1.0) {
  return {
    edge_id: id,
    from_node_id: from,
    to_node_id: to,
    relation: "READS_FIELD",
    field_pointer,
    evidence_kind: "EXPLICIT_REGISTRATION",
    confidence
  };
}

test("handles 0 nodes and 1 node cleanly", () => {
  const empty = computeTopologyLayout([], [], "layered", null);
  assert.equal(empty.positions.size, 0);

  const single = computeTopologyLayout([node("n1")], [], "layered", "n1");
  assert.equal(single.positions.size, 1);
  const singleRadial = computeTopologyLayout([node("n1")], [], "radial", "n1");
  assert.equal(singleRadial.positions.size, 1);
});

test("multiple connected nodes and disconnected components render without overlap", () => {
  const nodes = [
    node("wf", "WORKFLOW"),
    node("svc", "SERVICE_MODULE"),
    node("api", "EXTERNAL_ENDPOINT", "ep1"),
    node("isolated", "CONSUMER")
  ];
  const edges = [edge("e1", "wf", "svc"), edge("e2", "svc", "api")];

  for (const mode of ["layered", "radial"]) {
    const res = computeTopologyLayout(nodes, edges, mode, "api");
    assert.equal(res.positions.size, 4);
    const rects = Array.from(res.positions.values());
    for (let i = 0; i < rects.length; i++) {
      for (let j = i + 1; j < rects.length; j++) {
        const a = rects[i];
        const b = rects[j];
        const overlap =
          a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
        assert.equal(overlap, false, `overlap detected in ${mode} layout`);
      }
    }
  }
});

test("cycles terminate cleanly in computeConnectedPaths", () => {
  const edges = [edge("e1", "a", "b"), edge("e2", "b", "a")];
  const paths = computeConnectedPaths("a", edges);
  assert.equal(paths.upstreamNodeIds.has("b"), true);
  assert.equal(paths.downstreamNodeIds.has("b"), true);
});

test("large graph caps rendered nodes at MAX_RENDERED_NODES and drops dangling edges", () => {
  const nodes = Array.from({ length: 200 }, (_, i) => node(`n-${i}`));
  const edges = [edge("e-ok", "n-0", "n-1"), edge("e-dangling", "n-0", "missing-node")];

  const filtered = filterTopology(nodes, edges, {
    query: "",
    kindFilter: "ALL",
    severityFilter: "ALL",
    impactByNode: new Map(),
    unaffectedSet: new Set()
  });
  assert.equal(filtered.nodes.length, MAX_RENDERED_NODES);
  assert.equal(filtered.truncatedCount, 40);
  assert.equal(filtered.edges.length, 1);
  assert.equal(filtered.edges[0].edge_id, "e-ok");
});

test("filters critical drift, active adapter protection, and no-impact states", () => {
  const nodes = [node("wf", "WORKFLOW"), node("svc", "SERVICE_MODULE"), node("api", "EXTERNAL_ENDPOINT", "ep1")];
  const impactByNode = new Map([
    ["wf", { node_id: "wf", protection_status: "UNPROTECTED", residual_impact_score: 80 }],
    ["svc", { node_id: "svc", protection_status: "FULLY_PROTECTED", residual_impact_score: 0 }]
  ]);
  const focus = findFocusNodeId(nodes, "ep1", {
    findings: Array.from(impactByNode.values())
  });
  assert.equal(focus, "wf");

  const critOnly = filterTopology(nodes, [], {
    query: "",
    kindFilter: "ALL",
    severityFilter: "UNPROTECTED",
    impactByNode,
    unaffectedSet: new Set()
  });
  assert.deepEqual(critOnly.nodes.map((n) => n.node_id), ["wf"]);

  const protOnly = filterTopology(nodes, [], {
    query: "",
    kindFilter: "ALL",
    severityFilter: "FULLY_PROTECTED",
    impactByNode,
    unaffectedSet: new Set()
  });
  assert.deepEqual(protOnly.nodes.map((n) => n.node_id), ["svc"]);

  const noImpact = filterTopology(nodes, [], {
    query: "",
    kindFilter: "ALL",
    severityFilter: "UNPROTECTED",
    impactByNode: new Map(),
    unaffectedSet: new Set()
  });
  assert.equal(noImpact.nodes.length, 0);
});
