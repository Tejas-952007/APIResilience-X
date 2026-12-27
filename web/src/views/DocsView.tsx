import { useState } from "react";
import { NavId } from "../types";

interface DocsViewProps {
  onNavigate: (id: NavId) => void;
}

type DocChapterId =
  | "getting-started"
  | "observability"
  | "drift"
  | "topology"
  | "adapters"
  | "simulator"
  | "audit"
  | "cli-api"
  | "troubleshooting";

interface ChapterMeta {
  id: DocChapterId;
  title: string;
  subtitle: string;
  targetView?: NavId;
  targetLabel?: string;
}

const CHAPTERS: ChapterMeta[] = [
  {
    id: "getting-started",
    title: "Getting Started & Architecture",
    subtitle: "How APIResilience-X works from first observation to verified recovery.",
    targetView: "overview",
    targetLabel: "Open Overview"
  },
  {
    id: "observability",
    title: "1. API Observability & Security",
    subtitle: "Registering endpoints, live HTTP probing, SSRF defense, and secret redaction.",
    targetView: "observability",
    targetLabel: "Open API Observability"
  },
  {
    id: "drift",
    title: "2. Fingerprinting & Drift Detection",
    subtitle: "How statistical baselines detect renames, removals, and semantic shifts.",
    targetView: "drift",
    targetLabel: "Open Drift Intelligence"
  },
  {
    id: "topology",
    title: "3. Dependency Topology & Impact",
    subtitle: "Mapping downstream workflows, blast radius calculation, and historical snapshots.",
    targetView: "topology",
    targetLabel: "Open Dependency Topology"
  },
  {
    id: "adapters",
    title: "4. Safe Adapter Recovery (6 Stages)",
    subtitle: "Pure-data TransformOps, SHA-256 validation, regression gates, and human approval.",
    targetView: "adapters",
    targetLabel: "Open Adapter & Recovery"
  },
  {
    id: "simulator",
    title: "5. Simulator & 8 Drift Scenarios",
    subtitle: "Exact before/after payloads and expected outcomes for all 8 test scenarios.",
    targetView: "simulator",
    targetLabel: "Open Simulator Management"
  },
  {
    id: "audit",
    title: "6. Audit Chain & Outbox",
    subtitle: "Tamper-evident SHA-256 hash chaining and transactional SQLite outbox delivery.",
    targetView: "audit",
    targetLabel: "Open Audit & Evidence"
  },
  {
    id: "cli-api",
    title: "7. CLI, HTTP API & TUI Reference",
    subtitle: "Complete command reference for arx CLI, arx tui, and /api/* endpoints."
  },
  {
    id: "troubleshooting",
    title: "8. Troubleshooting & Error Solver",
    subtitle: "Exact causes and step-by-step fixes for 429, 503, SSRF, and synthesis rejections."
  }
];

export function DocsView({ onNavigate }: DocsViewProps) {
  const [chapterId, setChapterId] = useState<DocChapterId>("getting-started");
  const idx = CHAPTERS.findIndex((c) => c.id === chapterId);
  const chapter = CHAPTERS[idx] ?? CHAPTERS[0];
  const prevChapter = idx > 0 ? CHAPTERS[idx - 1] : null;
  const nextChapter = idx < CHAPTERS.length - 1 ? CHAPTERS[idx + 1] : null;

  function selectChapter(id: DocChapterId) {
    setChapterId(id);
    window.scrollTo({ top: 0, behavior: "smooth" });
  }

  return (
    <>
      <div className="page-header">
        <div>
          <h1 className="page-title">Documentation &amp; Reference</h1>
          <p className="page-subtitle">
            Complete beginner-friendly guide with architecture diagrams, real payloads, and CLI/TUI
            examples.
          </p>
        </div>
        <div className="row">
          <a
            href="https://tejas-952007.github.io/APIResilience-X/"
            target="_blank"
            rel="noopener noreferrer"
            className="badge info"
            style={{ padding: "8px 12px", textDecoration: "none" }}
          >
            Explore Full Technical Documentation &rarr;
          </a>
          {chapter.targetView && chapter.targetLabel && (
            <button
              type="button"
              className="primary"
              onClick={() => onNavigate(chapter.targetView!)}
            >
              {chapter.targetLabel}
            </button>
          )}
        </div>
      </div>

      <div className="docs-layout">
        <nav className="docs-toc" aria-label="Documentation chapters">
          <div className="nav-section-label">Chapters ({CHAPTERS.length})</div>
          {CHAPTERS.map((c) => (
            <button
              key={c.id}
              type="button"
              className={`docs-toc-item ${chapterId === c.id ? "active" : ""}`}
              aria-current={chapterId === c.id ? "page" : undefined}
              onClick={() => selectChapter(c.id)}
            >
              {c.title}
            </button>
          ))}
        </nav>

        <article className="docs-article">
          <div className="docs-chapter-head">
            <div className="mono muted" style={{ fontSize: 12 }}>
              Chapter {idx + 1} of {CHAPTERS.length}
            </div>
            <h2 style={{ margin: "4px 0 6px", fontSize: 22 }}>{chapter.title}</h2>
            <p className="muted" style={{ margin: 0 }}>
              {chapter.subtitle}
            </p>
          </div>

          {chapterId === "getting-started" && (
            <div className="docs-prose">
              <h3>What problem does APIResilience-X solve?</h3>
              <p>
                Modern applications depend on external APIs (payment gateways, customer profiles,
                inventory services). Sometimes an upstream provider deploys an{" "}
                <strong>undocumented breaking change</strong> — for example, renaming{" "}
                <code>name</code> to <code>display_name</code>, removing a required field, or
                returning strings instead of integers — without updating documentation.
              </p>
              <p>
                When that happens, your downstream services crash silently or fail in production.
                <strong>APIResilience-X</strong> continuously observes live HTTP responses, learns
                what normal behaviour looks like, detects drift, maps which internal workflows are
                affected, and synthesizes a <strong>verified, human-approved adapter</strong> to
                translate the changed response back into what your app expects.
              </p>

              <h3>End-to-End Runtime Pipeline</h3>
              <div className="docs-diagram">
                <svg viewBox="0 0 860 170" role="img" aria-label="End-to-End Pipeline">
                  <defs>
                    <marker id="doc-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto">
                      <path d="M 0 1 L 10 5 L 0 9 z" fill="#F07836" />
                    </marker>
                  </defs>
                  {[
                    { x: 16, title: "1. Probe", sub: "SSRF + Depth 64", stroke: "#38BDF8" },
                    { x: 158, title: "2. Fingerprint", sub: "Schema + Stats", stroke: "#38BDF8" },
                    { x: 300, title: "3. Drift Diff", sub: "Rename / Break", stroke: "#EAB308" },
                    { x: 442, title: "4. Impact", sub: "Blast Radius", stroke: "#EF4444" },
                    { x: 584, title: "5. Adapter", sub: "AST + Approval", stroke: "#22C55E" },
                    { x: 726, title: "6. Audit", sub: "SHA-256 Chain", stroke: "#F07836" }
                  ].map((box, i, arr) => (
                    <g key={box.title}>
                      <rect x={box.x} y={36} width={118} height={84} rx={6} fill="#25272D" stroke={box.stroke} strokeWidth={1.6} />
                      <text x={box.x + 59} y={70} textAnchor="middle" fill="#F4E8DC" fontSize="13" fontWeight="700">
                        {box.title}
                      </text>
                      <text x={box.x + 59} y={92} textAnchor="middle" fill="#9CA3AF" fontSize="11" fontFamily="var(--font-mono)">
                        {box.sub}
                      </text>
                      {i < arr.length - 1 && (
                        <line x1={box.x + 118} y1={78} x2={arr[i + 1].x - 3} y2={78} stroke="#F07836" strokeWidth={2} markerEnd="url(#doc-arrow)" />
                      )}
                    </g>
                  ))}
                </svg>
              </div>

              <h3>Key Terms Explained Simply</h3>
              <div className="table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>Term</th>
                      <th>Plain-English Meaning</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr>
                      <td className="mono">Endpoint</td>
                      <td>A specific upstream API route you monitor (e.g. <code>GET /users/usr_1</code>).</td>
                    </tr>
                    <tr>
                      <td className="mono">Observation</td>
                      <td>One real HTTP request and its captured status, latency, and sanitized JSON body.</td>
                    </tr>
                    <tr>
                      <td className="mono">Behaviour Fingerprint</td>
                      <td>A statistical summary learned from healthy observations (fields, types, ranges, latency).</td>
                    </tr>
                    <tr>
                      <td className="mono">Drift</td>
                      <td>Any unexpected change between new observations and your saved baseline fingerprint.</td>
                    </tr>
                    <tr>
                      <td className="mono">Blast Radius</td>
                      <td>The list of internal services and workflows that read a changed or broken JSON field.</td>
                    </tr>
                    <tr>
                      <td className="mono">TransformOp Adapter</td>
                      <td>A safe, non-executable data translation rule (e.g. <code>display_name -&gt; name</code>).</td>
                    </tr>
                  </tbody>
                </table>
              </div>

              <h3>Quick 6-Step Walkthrough</h3>
              <ol className="docs-steps">
                <li><strong>Register &amp; Observe:</strong> Add an endpoint in <em>API Observability</em> and click <strong>Observe Now</strong> while the upstream is healthy.</li>
                <li><strong>Save Baseline:</strong> In <em>Drift Intelligence</em>, click <strong>Save Baseline Fingerprint</strong>.</li>
                <li><strong>Map Dependencies:</strong> In <em>Dependency Topology</em>, add nodes (e.g. <code>crm-sync</code>) and edges (<code>READS_FIELD /name</code>).</li>
                <li><strong>Introduce Drift:</strong> In <em>Simulator Management</em>, activate <code>rename_name_to_display_name</code> on Customer API.</li>
                <li><strong>Observe &amp; Analyze:</strong> Click <strong>Observe Now</strong>, then <strong>Run Drift Diff</strong> and <strong>Analyze Dependency Impact</strong>.</li>
                <li><strong>Recover Safely:</strong> Use the 6-stage <strong>Recovery Wizard</strong> in <em>Adapter &amp; Recovery</em> to Propose, Validate, Regress, Approve, Activate, and Verify.</li>
              </ol>
            </div>
          )}

          {chapterId === "observability" && (
            <div className="docs-prose">
              <h3>How HTTP Observation Works</h3>
              <p>
                Unlike tools that only parse static OpenAPI files, APIResilience-X executes real
                HTTP requests via <code>arx-probe</code> (<code>BoundedHttpClient</code> +{" "}
                <code>ApiObserver</code>) and stores every outcome in SQLite.
              </p>

              <div className="docs-diagram">
                <svg viewBox="0 0 860 155" role="img" aria-label="SSRF-safe HTTP Probe Pipeline">
                  <defs>
                    <marker id="obs-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto">
                      <path d="M 0 1 L 10 5 L 0 9 z" fill="#F07836" />
                    </marker>
                  </defs>
                  {[
                    { x: 16, t: "1. Target URL", s: "Validate scheme", c: "#3B82F6" },
                    { x: 185, t: "2. DNS + IP Guard", s: "Block private IPs", c: "#EF4444" },
                    { x: 354, t: "3. Bounded HTTP", s: "Timeout + 10MB cap", c: "#F07836" },
                    { x: 523, t: "4. Classify Status", s: "200 / 429 / 503", c: "#F59E0B" },
                    { x: 692, t: "5. Redact & Save", s: "Scrub secrets -> DB", c: "#22C55E" }
                  ].map((b, i) => (
                    <g key={b.t}>
                      <rect x={b.x} y="34" width="144" height="76" rx="8" fill="#18191C" stroke={b.c} strokeWidth="2" />
                      <text x={b.x + 72} y="66" textAnchor="middle" fill="#F4E8DC" fontSize="13" fontWeight="700">
                        {b.t}
                      </text>
                      <text x={b.x + 72} y="88" textAnchor="middle" fill="#B4BCC8" fontSize="11.5">
                        {b.s}
                      </text>
                      {i < 4 && (
                        <line x1={b.x + 144} y1="72" x2={b.x + 169} y2="72" stroke="#F07836" strokeWidth="2" markerEnd="url(#obs-arrow)" />
                      )}
                    </g>
                  ))}
                </svg>
              </div>

              <div className="docs-callout info">
                <strong>Why we use live probing instead of OpenAPI specs:</strong> Upstream teams
                frequently ship undocumented hotfixes. Only live HTTP observation catches silent
                renames, <code>429</code> rate limits, and <code>503</code> outages in real time.
              </div>

              <h3>Built-In Security Defenses</h3>
              <ul>
                <li><strong>SSRF Protection:</strong> Blocks private IPv4 (<code>10.0.0.0/8</code>, <code>172.16.0.0/12</code>, <code>192.168.0.0/16</code>), cloud metadata (<code>169.254.169.254</code>), IPv6 NAT64/discard/link-local, DNS rebinding, and redirect loops. Local loopback (<code>127.0.0.1</code>) is only allowed when explicitly started with <code>--allow-local-http</code>.</li>
                <li><strong>Streaming Body Cap:</strong> Oversized responses are aborted mid-stream before exhausting memory.</li>
                <li><strong>JSON Max Depth (64):</strong> Deeply nested JSON payloads exceeding 64 levels are safely rejected with a structured error.</li>
                <li><strong>Secret Redaction:</strong> Sensitive headers (<code>Authorization</code>, <code>X-Api-Key</code>), query tokens, and transport error URLs are scrubbed before saving to SQLite or audit logs.</li>
              </ul>

              <h3>Example: Register &amp; Observe via HTTP API</h3>
              <pre>{`curl -s -X POST http://127.0.0.1:8080/api/endpoints \\
  -H "Content-Type: application/json" \\
  -d '{
    "endpoint_id": "cust-user-1",
    "service_name": "customer",
    "method": "GET",
    "path_template": "/users/usr_1",
    "base_url": "http://127.0.0.1:9101"
  }'

curl -s -X POST http://127.0.0.1:8080/api/observe \\
  -H "Content-Type: application/json" \\
  -d '{"endpoint_id": "cust-user-1"}'`}</pre>

              <h3>Example Stored Observation</h3>
              <pre>{`{
  "observation_id": "obs-1798374236325-0001",
  "endpoint_id": "cust-user-1",
  "status_code": 200,
  "outcome": "SUCCESS",
  "latency_ms": 2,
  "body_json": {
    "id": "usr_1",
    "name": "Ada Lovelace",
    "email": "ada@example.com",
    "tier": "enterprise"
  }
}`}</pre>
            </div>
          )}

          {chapterId === "drift" && (
            <div className="docs-prose">
              <h3>Three Dimensions of Drift</h3>
              <p>
                <code>BehaviouralDriftEngine</code> compares a recent observation window against your
                saved baseline fingerprint across three dimensions:
              </p>
              <ul>
                <li><strong>Structural:</strong> Added fields, removed fields, nullability widening, envelope wrapping/unwrapping, and field renames (using Jaro-Winkler string similarity + JSON type-Jaccard matching).</li>
                <li><strong>Semantic:</strong> Type incompatibilities (integer → string), format changes (UUID → integer), numeric scale shifts (cents → dollars), and enum distribution shifts.</li>
                <li><strong>Operational:</strong> HTTP status distribution changes (429 rate-limits, 503 outages), content-type changes, and latency p50/p95/MAD spikes.</li>
              </ul>

              <div className="docs-diagram">
                <svg viewBox="0 0 820 150" role="img" aria-label="Rename Detection">
                  <rect x="16" y="20" width="230" height="106" rx="6" fill="#25272D" stroke="#22C55E" strokeWidth="1.5" />
                  <text x="30" y="44" fill="#86EFAC" fontSize="11" fontWeight="700">BASELINE FINGERPRINT</text>
                  <text x="30" y="70" fill="#F4E8DC" fontSize="12" fontFamily="var(--font-mono)">{`{"name": "Ada Lovelace"}`}</text>
                  <text x="30" y="96" fill="#9CA3AF" fontSize="11" fontFamily="var(--font-mono)">/name presence: 100%</text>

                  <rect x="295" y="20" width="230" height="106" rx="6" fill="#25272D" stroke="#EAB308" strokeWidth="1.5" />
                  <text x="309" y="44" fill="#FDE047" fontSize="11" fontWeight="700">DRIFTED OBSERVATION</text>
                  <text x="309" y="70" fill="#F4E8DC" fontSize="12" fontFamily="var(--font-mono)">{`{"display_name": "Ada..."}`}</text>
                  <text x="309" y="96" fill="#9CA3AF" fontSize="11" fontFamily="var(--font-mono)">Jaro-Winkler + Type Match</text>

                  <rect x="574" y="20" width="230" height="106" rx="6" fill="#25272D" stroke="#F07836" strokeWidth="1.5" />
                  <text x="588" y="44" fill="#F07836" fontSize="11" fontWeight="700">DRIFT VERDICT</text>
                  <text x="588" y="70" fill="#F4E8DC" fontSize="12" fontFamily="var(--font-mono)">FieldRenamed (SoftBreaking)</text>
                  <text x="588" y="96" fill="#9CA3AF" fontSize="11" fontFamily="var(--font-mono)">/name &lt;- /display_name</text>
                </svg>
              </div>

              <h3>Four Compatibility Classifications</h3>
              <div className="table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>Classification</th>
                      <th>Meaning</th>
                      <th>Recommended Action</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr>
                      <td className="mono">NON_BREAKING</td>
                      <td>Benign additive field or ephemeral noise (UUIDs, timestamps).</td>
                      <td>No action needed.</td>
                    </tr>
                    <tr>
                      <td className="mono">SOFT_BREAKING</td>
                      <td>Lossless rename or envelope shift that a pure-data adapter can translate.</td>
                      <td>Generate &amp; validate adapter.</td>
                    </tr>
                    <tr>
                      <td className="mono">HARD_BREAKING</td>
                      <td>Required field removed, incompatible type, or scale/financial shift.</td>
                      <td>Adapter rejected; human fix required.</td>
                    </tr>
                    <tr>
                      <td className="mono">AMBIGUOUS</td>
                      <td>Insufficient evidence or sparse optional field absence.</td>
                      <td>Human review required.</td>
                    </tr>
                  </tbody>
                </table>
              </div>

              <div className="docs-callout warn">
                <strong>Why Clean Baselines Matter:</strong> Always click{" "}
                <strong>Save Baseline Fingerprint</strong> while the API is healthy. If drifted
                observations are already mixed into the baseline window, the engine sees{" "}
                <code>/name</code> as optional (e.g. 67% presence) and safely refuses to guess a
                rename (<code>MISSING_FIELD_NO_SAFE_DEFAULT</code>).
              </div>
            </div>
          )}

          {chapterId === "topology" && (
            <div className="docs-prose">
              <h3>Dependency Graph Model</h3>
              <p>
                APIResilience-X builds an explicit, evidence-backed dependency graph in SQLite. You
                register nodes (endpoints, services, components, workflows, consumers) and directed
                edges specifying which JSON pointer a consumer reads (for example,{" "}
                <code>crm-sync --[READS_FIELD /name]--&gt; cust-user-1</code>).
              </p>

              <div className="docs-diagram">
                <svg viewBox="0 0 820 130" role="img" aria-label="Blast Radius Propagation">
                  <rect x="20" y="34" width="180" height="60" rx="6" fill="#25272D" stroke="#EF4444" strokeWidth="1.5" />
                  <text x="110" y="60" textAnchor="middle" fill="#F4E8DC" fontSize="12" fontWeight="700">checkout-wf</text>
                  <text x="110" y="78" textAnchor="middle" fill="#FCA5A5" fontSize="10" fontFamily="var(--font-mono)">UNPROTECTED (Hop 2)</text>

                  <rect x="310" y="34" width="180" height="60" rx="6" fill="#25272D" stroke="#EAB308" strokeWidth="1.5" />
                  <text x="400" y="60" textAnchor="middle" fill="#F4E8DC" fontSize="12" fontWeight="700">crm-sync</text>
                  <text x="400" y="78" textAnchor="middle" fill="#FDE047" fontSize="10" fontFamily="var(--font-mono)">READS /name (Hop 1)</text>

                  <rect x="600" y="34" width="190" height="60" rx="6" fill="#25272D" stroke="#22C55E" strokeWidth="1.5" />
                  <text x="695" y="60" textAnchor="middle" fill="#F4E8DC" fontSize="12" fontWeight="700">cust-user-1</text>
                  <text x="695" y="78" textAnchor="middle" fill="#86EFAC" fontSize="10" fontFamily="var(--font-mono)">ACTIVE ADAPTER -&gt; SAFE</text>

                  <line x1="200" y1="64" x2="310" y2="64" stroke="#9CA3AF" strokeWidth="1.6" />
                  <line x1="490" y1="64" x2="600" y2="64" stroke="#9CA3AF" strokeWidth="1.6" />
                </svg>
              </div>

              <h3>Using the Interactive Topology Canvas</h3>
              <ul>
                <li><strong>Zoom &amp; Pan:</strong> Use <code>+</code> / <code>-</code>, <code>Fit</code>, or drag the canvas background to pan across large graphs.</li>
                <li><strong>Click to Inspect:</strong> Click any node or edge to open the right-hand Inspector showing criticality, hop distance, raw vs residual impact score, evidence kind, and active adapter status.</li>
                <li><strong>Historical Snapshot Reproduction:</strong> Every Impact Run stores an immutable snapshot + SHA-256 digest so past audits reproduce identically even after the live graph changes.</li>
              </ul>
            </div>
          )}

          {chapterId === "adapters" && (
            <div className="docs-prose">
              <h3>Why Pure-Data TransformOps?</h3>
              <p>
                Generated runtime code is dangerous — it can introduce arbitrary execution bugs or
                security holes. Instead, <code>arx-adapter</code> synthesizes a{" "}
                <strong>pure-data AST</strong> (<code>TransformOp</code>) executed by a bounded
                interpreter (<code>RestrictedTransformInterpreter</code>) with strict payload,
                depth, and operation-count limits.
              </p>

              <div className="docs-diagram">
                <svg viewBox="0 0 860 100" role="img" aria-label="Adapter Lifecycle">
                  {[
                    { x: 10, label: "1. Proposed", color: "#9CA3AF" },
                    { x: 152, label: "2. Validated", color: "#38BDF8" },
                    { x: 294, label: "3. Regressed", color: "#38BDF8" },
                    { x: 436, label: "4. Approved", color: "#EAB308" },
                    { x: 578, label: "5. Active", color: "#22C55E" },
                    { x: 720, label: "6. Verified", color: "#F07836" }
                  ].map((s) => (
                    <g key={s.label}>
                      <rect x={s.x} y={24} width={126} height={48} rx={6} fill="#25272D" stroke={s.color} strokeWidth={1.5} />
                      <text x={s.x + 63} y={53} textAnchor="middle" fill="#F4E8DC" fontSize="12" fontWeight="700">
                        {s.label}
                      </text>
                    </g>
                  ))}
                </svg>
              </div>

              <h3>The 6 Recovery Wizard Stages</h3>
              <ol className="docs-steps">
                <li><strong>Understand the problem:</strong> Compares expected consumer JSON against the latest upstream observation.</li>
                <li><strong>Review the proposal:</strong> Shows plain-English translation (e.g. <code>display_name -&gt; name</code>) and expandable AST + SHA-256 details.</li>
                <li><strong>Validate adapter safety:</strong> Verifies AST bounds, RFC 6901 pointers, and canonical SHA-256 integrity.</li>
                <li><strong>Run regression tests:</strong> Tests the adapter against your Consumer JSON Schema and baseline fixtures.</li>
                <li><strong>Human approval:</strong> Requires an explicit Actor name and confirmation dialog — never auto-approved.</li>
                <li><strong>Activate &amp; verify recovery:</strong> Activates the adapter and transforms the live drifted payload back to the consumer contract.</li>
              </ol>

              <h3>Example: Rename Transformation</h3>
              <pre>{`// Upstream Drifted Response:
{ "id": "usr_1", "display_name": "Ada Lovelace", "email": "ada@example.com" }

// Pure-Data TransformOp:
[ { "RenameField": { "from_pointer": "/display_name", "to_pointer": "/name" } } ]

// Recovered Consumer Response:
{ "id": "usr_1", "name": "Ada Lovelace", "email": "ada@example.com" }`}</pre>
            </div>
          )}

          {chapterId === "simulator" && (
            <div className="docs-prose">
              <h3>Three Local Simulated Services</h3>
              <p>
                APIResilience-X includes three real HTTP services for deterministic testing without
                paid external APIs: <strong>Customer API</strong> (<code>:9101</code>),{" "}
                <strong>Payment API</strong> (<code>:9102</code>), and{" "}
                <strong>Inventory API</strong> (<code>:9103</code>).
              </p>

              <div className="table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>Service</th>
                      <th>Scenario</th>
                      <th>What Changes</th>
                      <th>Recovery Outcome</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr>
                      <td>Customer</td>
                      <td className="mono">rename_name_to_display_name</td>
                      <td><code>name</code> → <code>display_name</code></td>
                      <td>Recoverable via <code>RenameField</code></td>
                    </tr>
                    <tr>
                      <td>Customer</td>
                      <td className="mono">required_field_removed</td>
                      <td><code>email</code> deleted</td>
                      <td>Safely rejected (<code>HARD_BREAKING</code>)</td>
                    </tr>
                    <tr>
                      <td>Customer / Inv</td>
                      <td className="mono">pagination_changed</td>
                      <td><code>items</code> → <code>data.records</code></td>
                      <td><code>EnvelopeChanged</code> (review)</td>
                    </tr>
                    <tr>
                      <td>Payment</td>
                      <td className="mono">data_type_changed</td>
                      <td><code>amount_cents</code> int → string</td>
                      <td>Safely rejected (lossy coercion)</td>
                    </tr>
                    <tr>
                      <td>Payment</td>
                      <td className="mono">semantic_meaning_changed</td>
                      <td><code>2500</code> cents → <code>25.00</code> dollars</td>
                      <td>Safely rejected (financial gate)</td>
                    </tr>
                    <tr>
                      <td>Payment</td>
                      <td className="mono">rate_limited429</td>
                      <td>HTTP 429 + <code>Retry-After</code></td>
                      <td>Operational drift alert</td>
                    </tr>
                    <tr>
                      <td>Pay / Inv</td>
                      <td className="mono">default_value_changed</td>
                      <td><code>USD</code> → <code>EUR</code> / <code>0</code> → <code>-1</code></td>
                      <td>Semantic/default change alert</td>
                    </tr>
                    <tr>
                      <td>Inventory</td>
                      <td className="mono">service_unavailable503</td>
                      <td>HTTP 503 outage</td>
                      <td>Operational drift alert</td>
                    </tr>
                  </tbody>
                </table>
              </div>

              <h3>Handling HTTP 429 (Rate Limit) &amp; HTTP 503 (Outage)</h3>
              <p>
                Not every API failure is a JSON schema change. When an upstream service throttles
                your app (<code>HTTP 429</code>) or goes down (<code>HTTP 503</code>),{" "}
                <strong>APIResilience-X</strong> classifies it as{" "}
                <strong>Operational Drift</strong> and plots it in the{" "}
                <em>Overview &rarr; Observation Latency &amp; Status Trend</em> and{" "}
                <em>HTTP Status Breakdown</em> graphs.
              </p>

              <div className="grid-2">
                <div>
                  <div className="mono muted" style={{ marginBottom: 6 }}>
                    Example: Payment API 429 Rate Limit
                  </div>
                  <pre>{`HTTP/1.1 429 Too Many Requests
Retry-After: 30
Content-Type: application/json

{
  "error": "rate_limit_exceeded",
  "retry_after_seconds": 30
}`}</pre>
                </div>
                <div>
                  <div className="mono muted" style={{ marginBottom: 6 }}>
                    Example: Inventory API 503 Outage
                  </div>
                  <pre>{`HTTP/1.1 503 Service Unavailable
Content-Type: application/json

{
  "error": "service_unavailable",
  "message": "Upstream inventory pool exhausted"
}`}</pre>
                </div>
              </div>

              <div className="docs-callout warn">
                <strong>Why adapters do NOT mask 429 / 503 errors:</strong> A pure-data adapter
                translates valid JSON shapes (like <code>display_name &rarr; name</code>). It never
                fabricates fake payment or inventory data during a <code>429</code> or{" "}
                <code>503</code> outage. Instead, the runtime alerts operators, logs the failure in
                the Status Breakdown graph, and records the outage in the tamper-evident audit chain.
              </div>
            </div>
          )}

          {chapterId === "audit" && (
            <div className="docs-prose">
              <h3>Tamper-Evident Hash Chain</h3>
              <p>
                Every state-changing action (observation, node/edge registration, impact run,
                adapter proposal, validation, regression, approval, activation, rollback, simulator
                change) records an entry in <code>audit/arx-audit.jsonl</code>. Each entry hashes
                the previous entry&apos;s hash together with its sequence number, actor, action, and
                payload. If any line is edited or deleted, <code>AUDIT BROKEN</code> is flagged
                immediately.
              </p>

              <h3>Transactional SQLite Outbox</h3>
              <p>
                To prevent database state and the JSONL audit log from drifting apart on crashes,
                SQLite writes an <code>audit_outbox</code> row in the same ACID transaction as the
                business mutation, then flushes it idempotently (<code>PENDING</code> →{" "}
                <code>IN_FLIGHT</code> → <code>DELIVERED</code>, with <code>DEAD_LETTER</code>{" "}
                visibility on repeated failure).
              </p>

              <div className="docs-diagram">
                <svg viewBox="0 0 860 140" role="img" aria-label="Transactional Outbox and Hash Chain">
                  <defs>
                    <marker id="aud-arrow" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="6" markerHeight="6" orient="auto">
                      <path d="M 0 1 L 10 5 L 0 9 z" fill="#F07836" />
                    </marker>
                  </defs>
                  {[
                    { x: 16, t: "1. SQLite ACID", s: "State + Outbox Row", c: "#3B82F6" },
                    { x: 230, t: "2. AuditFileLock", s: "Cross-process lock", c: "#F07836" },
                    { x: 444, t: "3. SHA-256 Link", s: "Hash(prev + payload)", c: "#A855F7" },
                    { x: 658, t: "4. JSONL Delivered", s: "Idempotent append", c: "#22C55E" }
                  ].map((b, i) => (
                    <g key={b.t}>
                      <rect x={b.x} y="28" width="184" height="76" rx="8" fill="#18191C" stroke={b.c} strokeWidth="2" />
                      <text x={b.x + 92} y="60" textAnchor="middle" fill="#F4E8DC" fontSize="13" fontWeight="700">
                        {b.t}
                      </text>
                      <text x={b.x + 92} y="82" textAnchor="middle" fill="#B4BCC8" fontSize="11.5">
                        {b.s}
                      </text>
                      {i < 3 && (
                        <line x1={b.x + 184} y1="66" x2={b.x + 214} y2="66" stroke="#F07836" strokeWidth="2" markerEnd="url(#aud-arrow)" />
                      )}
                    </g>
                  ))}
                </svg>
              </div>
            </div>
          )}

          {chapterId === "cli-api" && (
            <div className="docs-prose">
              <h3>CLI Subcommands</h3>
              <pre>{`arx migrate                     # Run idempotent SQLite migrations (V1..V8)
arx health                      # Verify SQLite connectivity & schema version
arx sim start                   # Start Customer (:9101), Payment (:9102), Inventory (:9103)
arx serve --allow-local-http    # Start Control Plane API + Web UI on :8080
arx tui --allow-local-http      # Launch interactive Ratatui terminal workspace
arx endpoint register ...       # Register an upstream endpoint
arx observe --endpoint-id ...   # Execute live HTTP observation
arx fingerprint --endpoint-id   # Save behavioural fingerprint
arx diff --endpoint-id ...      # Run drift detection
arx impact analyze ...          # Run adapter-aware blast-radius analysis
arx adapter propose/validate/regress/approve/activate/apply/rollback`}</pre>

              <h3>Ratatui TUI Keyboard Shortcuts (<code>arx tui</code>)</h3>
              <div className="table-wrap">
                <table>
                  <thead>
                    <tr>
                      <th>Key</th>
                      <th>Action</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr>
                      <td className="mono">1–8 / Tab / Left-Right</td>
                      <td>Switch between all 8 terminal workspace views</td>
                    </tr>
                    <tr>
                      <td className="mono">j / k / Up / Down</td>
                      <td>Select endpoint or adapter row</td>
                    </tr>
                    <tr>
                      <td className="mono">r</td>
                      <td>Refresh SQLite, audit chain &amp; live simulator health</td>
                    </tr>
                    <tr>
                      <td className="mono">o / d / i</td>
                      <td>Observe endpoint / Run Drift Diff / Run Impact Analysis</td>
                    </tr>
                    <tr>
                      <td className="mono">p / v / y</td>
                      <td>Propose adapter / Validate AST / Preview active recovery</td>
                    </tr>
                    <tr>
                      <td className="mono">q / Esc</td>
                      <td>Quit cleanly and restore terminal</td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </div>
          )}

          {chapterId === "troubleshooting" && (
            <div className="docs-prose">
              <h3>Quick Problem-Solving Guide</h3>
              <p>
                Use this guide whenever you hit a blocked step, an HTTP <code>429</code>/<code>503</code>{" "}
                alert, or an adapter synthesis rejection. Every safety block is intentional and
                tells you exactly what evidence is missing.
              </p>

              <div className="docs-callout err">
                <strong>1. Error: <code>MISSING_FIELD_NO_SAFE_DEFAULT: cannot synthesize missing &apos;/name&apos;</code></strong>
                <div style={{ marginTop: 6 }}>
                  <strong>Why it happened:</strong> Either the upstream API truly deleted a required
                  field without any replacement, <em>or</em> your saved baseline fingerprint already
                  contained mixed baseline + drifted observations (so the engine could not tell
                  which field was the original).
                </div>
                <div style={{ marginTop: 6 }}>
                  <strong>Exact Fix:</strong>
                  <ol className="docs-steps" style={{ marginTop: 4, marginBottom: 0 }}>
                    <li>Open <strong>API Simulators</strong> and click <strong>Reset</strong> on Customer API.</li>
                    <li>Open <strong>API Observability</strong> and click <strong>Observe Now</strong> once.</li>
                    <li>Open <strong>Drift Detection</strong> and click <strong>Save Baseline Fingerprint</strong>.</li>
                    <li>Activate <code>rename_name_to_display_name</code> in Simulators, observe once, run <strong>Drift Diff</strong>, then click <strong>Propose Adapter</strong>.</li>
                  </ol>
                </div>
              </div>

              <div className="docs-callout warn">
                <strong>2. Error: <code>HTTP 429 Too Many Requests</code> or <code>HTTP 503 Service Unavailable</code></strong>
                <div style={{ marginTop: 6 }}>
                  <strong>Why it happened:</strong> The upstream API is rate-limiting requests (<code>429</code>)
                  or experiencing an outage (<code>503</code>).
                </div>
                <div style={{ marginTop: 6 }}>
                  <strong>Exact Fix:</strong> Check the <strong>HTTP Status &amp; Operational Failure Breakdown</strong>{" "}
                  graph on <strong>Overview</strong>. Wait for the <code>Retry-After</code> window or
                  reset the fault in <strong>API Simulators</strong>, then re-observe. Adapters cannot
                  invent payloads for <code>429</code>/<code>503</code> outages.
                </div>
              </div>

              <div className="docs-callout err">
                <strong>3. Error: <code>SSRF_BLOCKED</code> when registering <code>127.0.0.1</code> or private IPs</strong>
                <div style={{ marginTop: 6 }}>
                  <strong>Why it happened:</strong> By default, <code>arx-probe</code> blocks all
                  private and loopback IP addresses to prevent Server-Side Request Forgery.
                </div>
                <div style={{ marginTop: 6 }}>
                  <strong>Exact Fix:</strong> When testing local simulators, start the server with{" "}
                  <code>arx serve --allow-local-http</code>. Public endpoints should always use{" "}
                  <code>https://</code>.
                </div>
              </div>

              <div className="docs-callout warn">
                <strong>4. Error: Approval or Activation button is disabled / returns 4xx</strong>
                <div style={{ marginTop: 6 }}>
                  <strong>Why it happened:</strong> The backend enforces a strict gate order:{" "}
                  <strong>Validate Safety</strong> &rarr; <strong>Run Regression Tests</strong> &rarr;{" "}
                  <strong>Approve (with non-empty Actor)</strong> &rarr; <strong>Activate</strong>.
                </div>
                <div style={{ marginTop: 6 }}>
                  <strong>Exact Fix:</strong> Follow Stages 2&ndash;6 in <strong>Adapter Recovery</strong>{" "}
                  and ensure your <strong>Operator Actor</strong> name is filled in (1&ndash;64
                  characters, no control characters).
                </div>
              </div>

              <div className="docs-callout ok">
                <strong>5. Latest Observation shows an old or non-JSON body</strong>
                <div style={{ marginTop: 6 }}>
                  <strong>Exact Fix:</strong> APIResilience-X intentionally never falls back to stale
                  JSON payloads when the latest observation returned an error or <code>503</code>.
                  Restore the upstream endpoint and click <strong>Observe Now</strong> to capture a
                  fresh <code>200 OK</code> JSON response.
                </div>
              </div>
            </div>
          )}

          <div className="docs-pager">
            <div>
              {prevChapter && (
                <button type="button" onClick={() => selectChapter(prevChapter.id)}>
                  &larr; {prevChapter.title}
                </button>
              )}
            </div>
            <div>
              {nextChapter && (
                <button
                  type="button"
                  className="primary"
                  onClick={() => selectChapter(nextChapter.id)}
                >
                  {nextChapter.title} &rarr;
                </button>
              )}
            </div>
          </div>
        </article>
      </div>
    </>
  );
}
