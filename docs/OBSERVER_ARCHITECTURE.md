# Real API Observer Architecture — APIResilience-X (Phase 2)

## 1. Overview

The **Real API Observer** (`arx_probe::ApiObserver`) executes bounded, SSRF-safe HTTP requests against registered `ApiEndpoint`s, redacts secrets, enforces JSON depth and byte caps, and persists versioned `ApiObservation` records to SQLite (`arx-store`) alongside tamper-evident audit entries.

```mermaid
flowchart LR
    CLI["arx observe / Test Harness"] --> Obs["ApiObserver (arx-probe)"]
    Obs -->|"validate_outbound_url + SsrfSafeDnsResolver"| Http["BoundedHttpClient (reqwest + rustls)"]
    Http -->|"Real HTTP"| Sim["External / Simulated APIs"]
    Sim -->|"Bounded Stream <= max_probe_body_bytes"| Obs
    Obs -->|"parse_json_bounded (depth <= 64) + redact_json_secrets"| Store["SqliteStore (observations V2)"]
    Obs -->|"OBSERVATION_RECORDED"| Audit["JsonlAuditSink (SHA-256 chain)"]
```

## 2. Observation Pipeline

1. **Endpoint Resolution:** Load `ApiEndpoint` from `StateStore::get_endpoint`.
2. **URL & DNS Validation:** `BoundedHttpClient` rejects embedded URL credentials, non-`https://` schemes (unless `allow_insecure_http_local` for `127.0.0.1`/`localhost`/`::1`), and resolves DNS once via `SsrfSafeDnsResolver` (`2,000 ms` timeout), blocking any private/loopback/link-local/benchmark/CGNAT/multicast IP.
3. **Bounded HTTP Execution:** `reqwest` executes with `Policy::none()` (no unvalidated redirects), `3,000 ms` connect timeout, configured total `http_timeout_ms`, and streaming chunk byte counting (`max_probe_body_bytes`, default 4 MiB).
4. **Header Allowlisting & Body Parsing:** Only `SAFE_RESPONSE_HEADERS` are retained. Non-empty bodies are parsed via `parse_json_bounded(bytes, json_max_depth)` (non-recursive iterative depth scan, default `64`) and sanitized via `redact_json_secrets`.
5. **Persistence & Audit:** `ApiObservation` is saved via `StateStore::save_observation` (never silently discarded) and logged to `JsonlAuditSink`.
