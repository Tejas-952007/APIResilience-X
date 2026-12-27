# Limitations, Future Scope & Research References — APIResilience-X

## 1. Honest Current Limitations
- **On-Demand Probing:** Observations are triggered via Web UI, HTTP API, CLI (`arx observe`), or external cron; there is no built-in background polling daemon yet.
- **Authenticated Upstream Headers:** Public `https://` endpoints and local simulators (`--allow-local-http`) work out-of-the-box; a UI/config flow for injecting `Authorization: Bearer` secret references from env/vault is not yet implemented.
- **Control-Plane Transformation:** Payload recovery runs via `/api/adapters/apply` and `arx adapter apply`; transparent inline reverse-proxy routing is not yet enabled.

## 2. Future Scope (Phase 8 Roadmap)
1. **Background Polling Scheduler:** Configurable `tokio::time::interval` worker for continuous autonomous probing and alerting.
2. **Env / Vault Secret-Ref Injection:** Zero-persistence `SecretString` header injection for authenticated enterprise third-party APIs.
3. **Inline Reverse-Proxy Gateway Mode:** Drop-in Axum reverse proxy applying active `TransformOp` adapters to live production traffic transparently.
4. **Protocol Expansion:** Extend behavioural fingerprinting and drift detection to gRPC/Protobuf and GraphQL schemas.

## 3. Verified Research & Technical References
1. **Hyrum's Law** — H. Wright & T. Winters (2017): https://www.hyrumslaw.com/
2. **Parallel Change (Expand & Contract)** — M. Fowler (2014): https://martinfowler.com/bliki/ParallelChange.html
3. **RFC 6901: JSON Pointer** — IETF (2013): https://datatracker.ietf.org/doc/html/rfc6901
4. **JSON Schema Draft 2020-12** — JSON Schema Org (2020): https://json-schema.org/specification
5. **OWASP SSRF Prevention Cheat Sheet** — OWASP Foundation: https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html
