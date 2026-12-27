# Security Threat Model & Safe Recovery Specification — APIResilience-X

**Agent:** AGENT E — SECURITY ENGINEER  
**Workspace:** `/home/tejas/APIResilience-X`  
**Date:** 2026-12-26  
**Scope:** End-to-end threat modeling, concrete security invariants, and fail-closed recovery controls for APIResilience-X.

> **Quality Control Legend:** Every major technical claim in this document is labeled with one of:  
> `VERIFIED FACT` | `TESTED RESULT` | `RECOMMENDATION` | `ASSUMPTION` | `UNKNOWN` | `BLOCKER`

---

## 1. System Context & Authoritative Stack

- **[VERIFIED FACT]** Per Phase 0 verification in [`SYSTEMS_AGENT_REPORT.md`](file:///home/tejas/APIResilience-X/docs/agents/SYSTEMS_AGENT_REPORT.md), the authoritative core technology stack is:
  - **Core Language:** Native Rust (`rustc 1.100.1` / `cargo 1.100.1` — `TESTED RESULT` verified installed on Ubuntu 24.04.5 LTS `x86_64`).
  - **HTTP/TLS:** `reqwest` + `hyper` / `axum` + `rustls` (TLS 1.2/1.3).
  - **Storage:** `rusqlite` (`sqlite3 3.45.1` — `TESTED RESULT` verified installed) + append-only JSONL audit logs.
  - **Sandboxing:** Declarative/pure-data transform DSL + `wasmtime` (in-process WASI/WebAssembly runtime) and/or `bubblewrap 0.9.0` (`bwrap` — `TESTED RESULT` verified installed).
- **[TESTED RESULT]** `wasmtime` and `wasmer` CLIs are `NOT FOUND` on the host (`SYSTEMS_AGENT_REPORT.md`); `wasmtime` must be linked as a Rust Cargo crate dependency (`RECOMMENDATION`).
- **[ASSUMPTION]** APIResilience-X operates as an autonomous/semi-autonomous API resilience proxy and drift-recovery engine that (a) probes external APIs, (b) infers schemas and detects structural/semantic drift, (c) synthesizes and executes response/request adapters, and (d) logs/audits all state transitions.

---

## 2. Threat Model & Trust Boundaries

### 2.1 Trust Boundaries
1. **TB-1 (External Network Boundary):** Untrusted third-party APIs, DNS resolvers, and redirects ↔ APIResilience-X outbound HTTP/TLS client (`reqwest`/`rustls`).
2. **TB-2 (Caller / Tenant Boundary):** Downstream services/tenants ↔ APIResilience-X proxy (`axum`/`hyper`).
3. **TB-3 (Sandbox Boundary):** Core Rust engine ↔ Generated/loaded adapter (Declarative DSL, `wasmtime`, or `bwrap`).
4. **TB-4 (Control & Persistence Boundary):** Core engine ↔ Secret store, SQLite (`rusqlite`), and append-only JSONL audit log.
5. **TB-5 (Human Governance Boundary):** Automated drift/adapter pipeline ↔ Operator approval gate.

### 2.2 Threat Matrix (STRIDE)

| Threat Category | Attack Vector | Impact | Primary Mitigation | Label |
| :--- | :--- | :--- | :--- | :--- |
| **Spoofing / MitM** | Rogue DNS, expired/self-signed certs, TLS downgrade | Credential theft, poisoned schema snapshots | `rustls` TLS 1.2/1.3 strict WebPKI verification + DNS-pinned `SocketAddr` | `RECOMMENDATION` |
| **Tampering** | Malicious adapter modification, audit log editing, SQLite tampering | Arbitrary data corruption, undetected compromise | SHA-256 hash pinning of adapters + hash-chained append-only JSONL audit logs | `RECOMMENDATION` |
| **Repudiation** | Unattributed auto-applies or silent rollbacks | No forensic trail after incident | Mandatory actor/system attribution + `fsync`-backed hash-chained audit entries | `RECOMMENDATION` |
| **Information Disclosure** | Secrets/PII leaked into schema snapshots, SQLite, or logs; SSRF to cloud metadata (`169.254.169.254`) | API key compromise, IAM role theft, GDPR/PII breach | Zero-secret persistence invariant, structural-only fingerprints, strict IP/CIDR SSRF denylist | `RECOMMENDATION` |
| **Denial of Service** | JSON bombs, Billion Laughs, deeply nested ASTs, slowloris, retry storms, infinite adapter loops | Engine OOM, CPU starvation, upstream self-DDoS | Streaming byte caps, JSON depth/key limits, bounded per-phase timeouts, retry budgets, `wasmtime` fuel/memory limits | `RECOMMENDATION` |
| **Elevation of Privilege** | Adapter escaping sandbox (`eval`, shell, filesystem, network), prompt injection into LLM synthesizer | Host RCE, lateral movement | Pure-data DSL default, zero-capability `wasmtime`/`bwrap` sandbox, mandatory Tier 2 human approval gate | `RECOMMENDATION` |

---

## 3. Safe Recovery Rules, Invariants & Fail-Closed Defaults

### Area 1: Untrusted External API Responses

- **[RECOMMENDATION] Fail-Closed Default:** Any external API response, redirect, DNS resolution, or header that violates size, depth, scheme, IP-range, or parser invariants MUST be rejected immediately and never passed to schema inference, adapter synthesis, or downstream callers.
- **Concrete Invariants:**
  - **INV-1.1 (SSRF IP/CIDR Denylist):** Before opening any TCP socket, reject all resolved IPs matching:
    - IPv4: `0.0.0.0/8` (unspecified), `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16` (RFC 1918), `100.64.0.0/10` (CGNAT), `127.0.0.0/8` (loopback), `169.254.0.0/16` (link-local / cloud metadata), `224.0.0.0/4` (multicast), `240.0.0.0/4` (reserved).
    - IPv6: `::/128`, `::1/128`, `fe80::/10` (link-local), `fc00::/7` (ULA), `ff00::/8` (multicast), and IPv4-mapped IPv6 (`::ffff:0:0/96`) normalized and checked against the IPv4 denylist.
  - **INV-1.2 (DNS Rebinding Prevention):** Resolve DNS **once** per request, validate **every** returned `IpAddr` against `INV-1.1`, and pin the validated `SocketAddr` directly into `reqwest::ClientBuilder::resolve` (or custom `hyper` connector) so no second DNS lookup occurs at `connect()` time.
  - **INV-1.3 (Scheme & Redirect Lockdown):** Allow `https://` only in production (`http://` forbidden unless explicitly enabled in a non-production dev profile). Disable automatic redirects (`reqwest::redirect::Policy::none()`) by default; if explicitly enabled for a specific endpoint, cap at 3 hops and re-run `INV-1.1` + `INV-1.2` + `https://`-only checks on every `Location` target.
  - **INV-1.4 (TLS Enforcement):** Use `rustls` with TLS 1.2/1.3 only and WebPKI root certificates. `danger_accept_invalid_certs(true)` and `danger_accept_invalid_hostnames(true)` MUST be compile-time/config-time forbidden in production builds.
  - **INV-1.5 (Response Size Caps):** Enforce a hard `Content-Length` pre-check AND a streaming byte counter that aborts the body read mid-stream if exceeded. Defaults: **4 MiB** for drift probes/snapshots; **16 MiB** hard ceiling for proxied JSON payloads.
  - **INV-1.6 (JSON Bomb / AST DoS Prevention):**
    - Disable XML/YAML parsing in the core drift engine (eliminates Billion Laughs / XXE).
    - Enforce `serde_json` recursion depth <= **64** (stricter than `serde_json`'s default 128), max object keys per document <= **10,000**, max single string length <= **1 MiB**, and max array elements <= **10,000** via a custom `serde::de::Visitor` / streaming token counter.
  - **INV-1.7 (Header Injection & Request Smuggling Prevention):** Reject or strip any header name/value containing `\r`, `\n`, or `\0`. Strip hop-by-hop headers (`Connection`, `Keep-Alive`, `Proxy-Authenticate`, `Proxy-Authorization`, `TE`, `Trailer`, `Transfer-Encoding`, `Upgrade`) before forwarding.
  - **INV-1.8 (Prompt Injection Containment — if LLM is ever used):**
    - **[ASSUMPTION]** Phase 1+ may optionally use an LLM for semantic drift explanation or adapter drafting.
    - External API payloads, field names, and error bodies MUST be treated strictly as untrusted data, never concatenated into system instructions, and enclosed in randomized delimiters.
    - LLM output MUST NEVER execute directly; it may only propose a declarative DSL or WASM candidate that passes deterministic validation, sandboxing (Area 3), and approval gates (Area 4).

---

### Area 2: Secrets and Sensitive Data

- **[RECOMMENDATION] Fail-Closed Default:** Zero secrets in SQLite, JSONL audit logs, schema snapshots, or error responses. If redaction fails or encounters an unparseable payload in a sensitive context, drop the payload body and log metadata only.
- **Concrete Invariants:**
  - **INV-2.1 (Credential Isolation & Memory Hygiene):** API keys, Bearer tokens, OAuth client secrets, and mTLS private keys MUST be loaded from an external secret manager / OS keyring / environment secret reference, wrapped in `secrecy::SecretString` (with `zeroize` on drop), and injected **only** at the outbound `reqwest`/`hyper` transport layer immediately prior to TLS encryption.
  - **INV-2.2 (Zero-Secret-in-SQLite/Logs Policy):** Neither `rusqlite` tables nor JSONL audit logs may ever persist raw `Authorization`, `Proxy-Authorization`, `Cookie`, `Set-Cookie`, `X-API-Key`, `X-Auth-Token`, or URL query parameters matching `(?i)(api_?key|token|secret|password|auth|signature|jwt|session)`.
  - **INV-2.3 (Structural-Only Fingerprints):** Schema fingerprints and drift diffs stored in SQLite MUST record **field paths, inferred types, nullability, and structural hashes** — never raw leaf values.
  - **INV-2.4 (Deterministic PII & Token Redaction):** Any debug snapshot or sample payload retained for operator review MUST pass through a pre-persistence redaction pipeline that:
    1. Redacts values under sensitive key names (`email`, `phone`, `ssn`, `dob`, `password`, `token`, `secret`, `address`, `card_number`, `cvv`).
    2. Scans string values with regexes for Bearer/JWT tokens (`eyJ...`), cloud/SaaS key prefixes (`AKIA...`, `ghp_...`, `sk_live_...`), emails, and PAN/credit-card patterns, replacing matches with `"[REDACTED:<category>]"`.

---

### Area 3: Adapter Sandboxing

- **[RECOMMENDATION] Fail-Closed Default:** No adapter may execute in-process as native Rust/C code or via OS shell (`sh -c`). Any sandbox initialization failure, capability violation, memory limit breach, or fuel/timeout exhaustion MUST abort adapter execution and fail closed.
- **Concrete Invariants:**
  - **INV-3.1 (Tiered Execution Hierarchy):**
    1. **Primary — Declarative Pure-Data Transform DSL:** Non-Turing-complete JSON-to-JSON transform AST (field rename, path projection, type coercion, constant/default injection). Zero loops, zero I/O, bounded AST depth (<= 16) and op count (<= 256).
    2. **Secondary — `wasmtime` In-Process Sandbox:** Used only when a transform cannot be expressed in the declarative DSL. Configured with **zero WASI filesystem preopens**, **zero network sockets**, **zero host env/clock access**, deterministic execution, linear memory cap (<= **16 MiB**), and `Store::set_fuel` / epoch interruption (<= **1,000,000 fuel** / **50 ms** wall-clock).
    3. **Tertiary — `bubblewrap 0.9.0` (`bwrap`) Subprocess Isolation:** Reserved for legacy/external binary adapters only if `wasmtime` is inapplicable. Must invoke `bwrap` with `--unshare-all`, `--die-with-parent`, `--new-session`, `--tmpfs /tmp`, **no `--share-net`**, read-only minimal bind mounts, `RLIMIT_AS` / `RLIMIT_CPU` / `RLIMIT_NOFILE`, and a strict seccomp-bpf allowlist.
  - **INV-3.2 (Zero Arbitrary Capabilities):** Generated adapters MUST NOT have access to `eval`, dynamic code loading, shell execution, filesystem read/write, DNS, or outbound network sockets.
  - **INV-3.3 (Deterministic I/O Contract):** Every adapter accepts `(input_json_bytes, adapter_config)` and returns `(output_json_bytes)` or a typed `AdapterError`. Side effects are structurally impossible.

---

### Area 4: Approval Gates

- **[RECOMMENDATION] Fail-Closed Default:** Unapproved or unpinned adapters MUST NEVER execute in production traffic. Any hash mismatch or signature failure MUST immediately halt loading and trigger quarantine/rollback.
- **Concrete Invariants:**
  - **INV-4.1 (Risk Tiering Policy):**
    - **Tier 0 (Auto-Apply Eligible):** Deterministic, lossless, additive, low-blast-radius changes expressed in the **Declarative DSL only** (e.g., ignoring newly added optional upstream fields, reversible field-name alias) that pass 100% of golden contract tests and shadow-replay with 0% error delta.
    - **Tier 1 (Canary + Operator Notification):** Reversible type widening or nullable field handling with explicit safe defaults; requires canary rollout (e.g., 5% traffic) and automated health verification before full promotion.
    - **Tier 2 (Mandatory Human Approval):** Any semantic change, lossy coercion (e.g., `float -> int`, truncation, enum remapping), field deletion/splitting, auth/error-code remapping, **any `wasmtime` or `bwrap` adapter**, or any adapter targeting a `critical`-tier endpoint (e.g., payments, auth, mutations).
  - **INV-4.2 (Cryptographic Hash Pinning):** Every approved adapter artifact (canonicalized DSL JSON or WASM binary) MUST be pinned in SQLite with its `SHA-256` digest (`sha256:<hex>`). Tier 2 approvals MUST additionally record an operator identity and timestamp (and Ed25519 signature if multi-operator governance is enabled).
  - **INV-4.3 (Load-Time Verification):** Before executing any adapter, the runtime MUST compute `SHA-256(artifact_bytes)` and verify constant-time equality against the pinned `approved_sha256` in SQLite. Mismatch -> fail closed + critical audit alert.

---

### Area 5: Retry and Timeout Controls

- **[RECOMMENDATION] Fail-Closed Default:** All network and sandbox operations MUST have finite, bounded timeouts. Unbounded retries and un-jittered fixed-interval retries are forbidden.
- **Concrete Invariants:**
  - **INV-5.1 (Bounded Per-Phase Timeouts):**
    - DNS resolution: **2,000 ms**
    - TCP connect: **3,000 ms**
    - TLS handshake (`rustls`): **3,000 ms**
    - Time-to-First-Byte (response headers): **5,000 ms**
    - Total end-to-end upstream request: **15,000 ms**
    - Adapter execution (DSL / `wasmtime`): **50 ms**
  - **INV-5.2 (Idempotency-Gated Jittered Backoff):**
    - Only idempotent methods (`GET`, `HEAD`, `OPTIONS`, or `PUT`/`POST` carrying an explicit `Idempotency-Key`) may be retried; non-idempotent requests default to **0 retries**.
    - Max retries: **2** (3 total attempts) using full-jitter exponential backoff (`sleep = rand(0, min(cap_ms, base_ms * 2^attempt))`, `base_ms = 100`, `cap_ms = 2000`).
    - Respect `Retry-After` headers only up to a hard cap of **60,000 ms**; if exceeded, fail immediately.
  - **INV-5.3 (Per-Endpoint Circuit Breaker):** Maintain an independent circuit breaker (`Closed` → `Open` → `Half-Open`) per `(tenant_id, endpoint_id)`. Trip to `Open` when error rate >= **50%** over a minimum window of **20 requests** (or **5 consecutive** 5xx/timeout failures). Cooldown in `Open` for **30 s** before permitting **1** probe in `Half-Open`.
  - **INV-5.4 (Global & Per-Endpoint Retry Budget):** Enforce a sliding-window retry budget capping retries at **<= 10%** of total requests (plus a small burst allowance of 3) to prevent retry storms from DDoSing degraded upstream APIs.

---

### Area 6: Audit Logging

- **[RECOMMENDATION] Fail-Closed Default:** State-mutating control-plane actions (adapter generation, approval, promotion, rollback, policy change) MUST fail closed if the audit log write + `fsync` fails.
- **Concrete Invariants:**
  - **INV-6.1 (Tamper-Evident Hash-Chained Append-Only Log):** Every audit event is written to an append-only JSONL file (`0600` permissions) AND/OR an append-only SQLite `audit_log` table where each entry contains:
    - `seq` (monotonic sequence number), `timestamp_utc`, `event_type`, `tenant_id`, `endpoint_id`, `actor`, `payload` (redacted per `INV-2.2`/`INV-2.4`), `prev_hash`, and `entry_hash = SHA-256(prev_hash || seq || timestamp_utc || canonical_payload)`.
  - **INV-6.2 (Mandatory Event Coverage):** The following events MUST be logged without exception:
    1. Outbound probe execution & outcome
    2. Schema drift detection & classification (breaking vs. non-breaking)
    3. Adapter synthesis / candidate creation (with `artifact_sha256`)
    4. Approval / rejection decision (with `actor` and `tier`)
    5. Canary promotion & full activation
    6. Automatic or manual rollback (with trigger reason)
    7. Security policy violations (SSRF block, TLS error, hash mismatch, sandbox trap, circuit-breaker trip)
  - **INV-6.3 (Integrity Verification & Checkpointing):** Provide a CLI/startup verifier that walks the hash chain from genesis (`prev_hash = 0^64`) to tip and halts/alerts on any broken link. Periodically export tip hashes to an external WORM/append-only sink if deployed in high-threat environments.

---

### Area 7: Rollback

- **[RECOMMENDATION] Fail-Closed Default:** On any post-activation regression, the engine MUST revert atomically to the prior known-good state rather than continuing to serve traffic through a failing adapter.
- **Concrete Invariants:**
  - **INV-7.1 (Atomic Version Pointer):** Active adapter selection per `(tenant_id, endpoint_id)` is governed by an atomic pointer row in SQLite (`active_version_id`, `previous_version_id`, `mode: PassThrough | Adapter | Quarantine`) updated inside a single `BEGIN IMMEDIATE` ACID transaction, with an in-memory `ArcSwap` mirror for lock-free sub-millisecond reads.
  - **INV-7.2 (Automatic Rollback Triggers):** Trigger instant rollback if any of the following occur within a rolling evaluation window (e.g., 50 requests or 60 s):
    - Adapter-transformed response fails downstream schema validation or triggers a `5xx` error rate **> 5%** above pre-change baseline.
    - Adapter sandbox traps, panics, or exhausts fuel/memory on **>= 3** requests.
    - Adapter transformation p99 latency exceeds **2x** baseline (or > 40 ms).
  - **INV-7.3 (Safe Fallback Target & Anti-Flapping):** Rollback reverts to `previous_version_id` if verified healthy, or to `PassThrough` (if upstream is compatible) or `Quarantine` (fail-closed `503`) if upstream has drifted incompatibly. Enforce a **5-minute cooldown** before any new auto-apply may be attempted on the same endpoint to prevent version flapping.

---

### Area 8: Failure Containment

- **[RECOMMENDATION] Fail-Closed Default:** Failures in one upstream API, tenant, or adapter MUST be strictly isolated and MUST NOT degrade unrelated endpoints or corrupt downstream state.
- **Concrete Invariants:**
  - **INV-8.1 (Per-Endpoint & Per-Tenant Bulkheads):** Isolate `tokio::sync::Semaphore` concurrency limits, circuit breakers, retry budgets, and adapter registries per `(tenant_id, endpoint_id)`. A saturated or failing endpoint cannot exhaust connection pools or worker slots for other endpoints.
  - **INV-8.2 (Explicit Fail-Closed vs. Fail-Open Matrix):**

| Failure Scenario | Required Policy | Rationale | Label |
| :--- | :--- | :--- | :--- |
| SSRF check failure / DNS rebinding detected | **FAIL CLOSED** (abort request, log alert) | Prevents internal network & metadata pivoting | `RECOMMENDATION` |
| TLS certificate / hostname verification failure | **FAIL CLOSED** (abort request) | Prevents MitM credential/data interception | `RECOMMENDATION` |
| Adapter SHA-256 hash mismatch | **FAIL CLOSED** (refuse load, quarantine endpoint) | Prevents tampered/unapproved code execution | `RECOMMENDATION` |
| Adapter sandbox trap / OOM / fuel exhaustion | **FAIL CLOSED** (abort transform, trigger rollback) | Prevents DoS and corrupted responses | `RECOMMENDATION` |
| Audit log write failure on approval/rollback | **FAIL CLOSED** (abort state mutation) | Preserves non-repudiation & forensic chain | `RECOMMENDATION` |
| Unapproved Tier 2 drift on `critical` endpoint (auth, payments, mutations) | **FAIL CLOSED** (`502/503` structured error) | Prevents silent data loss or semantic corruption | `RECOMMENDATION` |
| Unrecoverable drift on `non-critical` read-only endpoint (explicit opt-in) | **CONTAINED DEGRADATION** (stale-while-error cache or raw pass-through if configured) | Preserves availability only where explicitly safe | `RECOMMENDATION` |

---

## 4. Open Unknowns & Phase 1 Verification Gates

- **[UNKNOWN]** Whether APIResilience-X will support multi-tenant deployments in Phase 1 or single-tenant local proxy mode first; `INV-8.1` assumes `(tenant_id, endpoint_id)` keying from day one so multi-tenancy does not require retrofitting isolation boundaries.
- **[UNKNOWN]** Whether an LLM will be integrated in Phase 1 for semantic drift analysis; if deferred, `INV-1.8` remains a dormant guardrail.
- **[RECOMMENDATION]** Before any Phase 1 release, implement automated security unit/integration tests covering: (1) SSRF IPv4/IPv6/redirect bypass attempts, (2) 100-level nested JSON bomb & 5 MiB stream abort, (3) secret/JWT redaction in SQLite & JSONL logs, (4) `wasmtime` fuel exhaustion & zero-FS/net enforcement, (5) adapter hash-mismatch rejection, and (6) hash-chain tamper detection.
