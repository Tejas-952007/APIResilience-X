# C. API Observation & Network Security (`arx-probe`)

::: info What you will learn
- How APIResilience-X captures real HTTP observations safely.
- How SSRF, DNS rebinding, oversized payloads, and deeply nested JSON attacks are blocked.
- How secrets are redacted before anything hits SQLite or audit logs.
:::

**In one sentence:** `arx-probe` executes real HTTP requests inside strict memory, timeout, depth, and IP-allowlist boundaries so observing an untrusted API can never compromise the host.

---

## Why can't we just use a normal HTTP client?

If an operator registers a URL pointing to `http://169.254.169.254/latest/meta-data/` or a malicious server streams a 5 GB response or 10,000-level nested JSON, a naive `reqwest::get()` call can leak cloud credentials or crash the process.

<ExplainSimply
  title="SSRF & DNS Rebinding Defense"
  simple="Before connecting to any website, APIResilience-X checks the actual IP address behind the domain name and blocks private, local, or cloud-metadata addresses."
  why="Attackers sometimes use clever domain names that resolve to 127.0.0.1 or internal cloud IPs; checking the resolved IP right before connecting stops that trick."
>
  <p><code>BoundedHttpClient</code> wires a custom <code>DnsResolver</code> into <code>reqwest</code> so every resolved IPv4 and IPv6 address is checked against special-purpose ranges before TCP connect. Automatic redirects are also restricted to prevent open-redirect pivots.</p>
</ExplainSimply>

<div class="arx-security">
  <strong>Security boundary:</strong> Loopback HTTP (<code>http://127.0.0.1:*</code>) is blocked by default. It is enabled only when you explicitly pass <code>--allow-local-http</code> for local simulator testing.
</div>

## Observation Lifecycle

```mermaid
sequenceDiagram
  participant Caller as CLI / Control Plane
  participant Obs as ApiObserver
  participant Client as BoundedHttpClient
  participant DNS as SSRF DNS Resolver
  participant Store as SqliteStore + AuditSink

  Caller->>Obs: observe(endpoint, params, body, headers)
  Obs->>Client: validate_outbound_url(url)
  Client->>DNS: resolve & check all IPs
  alt Blocked IP / Private / Metadata
    DNS-->>Obs: ArxError::SecurityViolation
  else Allowed IP
    Client->>Client: stream body <= max_response_bytes
    Client-->>Obs: ProbeResponse (status, headers, body, latency)
    Obs->>Obs: enforce_json_max_depth(body, 64)
    Obs->>Obs: redact headers, JSON secrets, error strings
    Obs->>Store: save_observation + append(OBSERVATION_CAPTURED)
  end
```

<div class="arx-takeaway">
  <strong>Key takeaway:</strong> Every observation is IP-validated, stream-bounded, depth-checked (≤ 64), and secret-scrubbed before persistence.
</div>

<details class="arx-deep-dive">
<summary>Deep Dive: Blocked IP Ranges, Depth-64 Scan & Secret Redaction</summary>

- **Blocked IPv4 (`crates/arx-probe/src/lib.rs`):** `127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `169.254.0.0/16`, `100.64.0.0/10`, `198.18.0.0/15`, multicast, broadcast.
- **Blocked IPv6:** `::1`, `::`, `fc00::/7`, `fe80::/10`, `ff00::/8`, NAT64 `64:ff9b::/96`, Discard-Only `100::/64`, and IPv4-mapped `::ffff:*`.
- **JSON Max Depth (`crates/arx-core/src/json_depth.rs`):** `enforce_json_max_depth(bytes, 64)` scans nesting linearly before `serde_json` parses, ignoring braces inside strings.
- **Error Sanitization (`crates/arx-probe/src/observer.rs`):** `sanitize_error_message` strips URLs, query parameters, and bearer tokens before persisting `error_message`.

</details>

**Next:** Learn how observations become baselines in [Behavioural Fingerprinting](/subsystems/fingerprinting).
