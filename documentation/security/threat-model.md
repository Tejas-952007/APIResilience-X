# L. Security & Threat Model

*Note: This documents implemented engineering controls and residual risks; it does not claim formal third-party security certification.*

## 1. Assets & Trust Boundaries
- **Assets:** SQLite operational database (`data/arx.db`), append-only audit log (`audit/arx-audit.jsonl`), upstream API credentials/headers, and active adapter specifications (`TransformOp` + `artifact_sha256`).
- **Trust Boundaries:**
  1. Untrusted upstream HTTP responses entering `arx-probe`.
  2. Untrusted JSON payloads entering `arx-drift` and `arx-adapter`.
  3. Browser/API inputs entering `arx-cli` (`/api/*`).
  4. Cross-process filesystem/SQLite access (`arx serve` + `arx tui` + CLI).

## 2. Threat Scenarios & Implemented Mitigations

| Threat | Mitigation | Source |
| --- | --- | --- |
| **SSRF & DNS Rebinding** | Validates resolved IPv4/IPv6 addresses in `DnsResolver` before connect; blocks private, loopback, metadata (`169.254.169.254`), NAT64, discard, and IPv4-mapped IPv6; disables unsafe redirects | `crates/arx-probe/src/lib.rs` |
| **Oversized Response / DoS** | Streaming byte-cap abort (`max_response_bytes`) + connect/request timeouts | `crates/arx-probe/src/lib.rs` |
| **JSON Depth Stack Exhaustion** | Linear pre-parse nesting scan (`enforce_json_max_depth`, default `64`) | `crates/arx-core/src/json_depth.rs` |
| **Secret Leakage** | Header/JSON secret masking (`RedactedString`) + transport error URL/token sanitization | `crates/arx-core/src/redaction.rs` |
| **Adapter Code Execution / Tampering** | Pure-data `TransformOp` AST (no `eval`/scripts) + canonical `artifact_sha256` verified at validation, regression, approval, and apply | `crates/arx-adapter/src/` |
| **Approval / Regression Bypass** | Transactional approval requiring passing regression bound to exact `artifact_sha256` + trimmed non-empty actor | `crates/arx-cli/src/api.rs`, `crates/arx-store/src/sqlite.rs` |
| **Audit Tampering / Race** | `BEGIN IMMEDIATE` migrations, atomic `audit_outbox`, `AuditFileLock`, SHA-256 hash chain | `crates/arx-store/src/` |

## 3. Residual Risks & Explicit Non-Goals
- `--allow-local-http` explicitly permits loopback HTTP for local simulator testing and must not be used for untrusted multi-tenant URLs.
- No built-in multi-user OAuth/RBAC gateway is implemented on `:8080`; bind `arx serve` to loopback (`127.0.0.1:8080`) behind an authenticated reverse proxy in shared environments.
