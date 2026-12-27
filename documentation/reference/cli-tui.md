# J. CLI & Ratatui TUI Handbook

**Source Files:** `crates/arx-cli/src/main.rs`, `crates/arx-cli/src/tui.rs`.

---

## 1. Global Flags & Environment Variables

| Flag | Env Var | Default |
| --- | --- | --- |
| `--db-path <PATH>` | `ARX_DB_PATH` | `data/arx.db` |
| `--audit-dir <DIR>` | `ARX_AUDIT_DIR` | `audit` |
| `--log-format <FMT>` | `ARX_LOG_FORMAT` | `pretty` (`pretty` or `json`) |

---

## 2. CLI Subcommands (`arx --help`)

- `arx migrate`: Run SQLite V1–V8 migrations idempotently and exit.
- `arx health`: Verify SQLite connectivity and migration status.
- `arx serve [--listen 127.0.0.1:8080] [--allow-local-http]`: Start Axum control plane & React console.
- `arx sim start | scenario | status`: Start or control Customer (`:9101`), Payment (`:9102`), and Inventory (`:9103`).
- `arx endpoint register | list`: Register or list monitored endpoints.
- `arx observe --endpoint-id <ID> [--allow-local-http]`: Execute live HTTP observation.
- `arx observations list --endpoint-id <ID>`: Inspect persisted observations.
- `arx fingerprint --endpoint-id <ID> [--limit 50]`: Save behavioural baseline fingerprint.
- `arx diff --endpoint-id <ID> [--limit 10]`: Run drift detection.
- `arx dependency register node|edge | list | inspect | graph`: Manage dependency graph.
- `arx impact analyze | history | reproduce`: Run or reproduce adapter-aware impact analysis.
- `arx adapter propose | validate | regress | approve | reject | activate | apply | rollback | list`: Full adapter governance lifecycle.
- `arx tui [--allow-local-http] [--sim-customer-url ...]`: Launch the interactive Ratatui terminal control plane.

---

## 3. Ratatui TUI (`arx tui`)

`arx tui` renders a Graphite + Burnt Orange 8-tab terminal workspace:
- **Tabs (`1–8` / `Tab` / `←` `→`):** `1:Overview`, `2:Endpoints`, `3:Drift`, `4:Topology`, `5:Impact`, `6:Adapters`, `7:Audit`, `8:Help`.
- **Navigation (`j`/`k` or `↑`/`↓`):** Select endpoint or adapter row.
- **Actions:** `r` refresh, `o` observe, `d` drift diff, `i` impact analysis, `p` propose adapter, `v` validate AST, `y` apply active adapter preview, `q`/`Esc` quit cleanly.
- **Safety:** `approve` and `activate` are intentionally omitted from single-key TUI shortcuts so human confirmation always uses explicit CLI flags or the Web Console confirmation dialog.
