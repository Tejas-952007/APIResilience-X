# APIResilience-X — Final Demo Runbook

## 1. Prerequisites & Build
```bash
cargo build -p arx-cli
cd web && npm install && npm run build && cd ..
```

## 2. Automated 9-Step End-to-End Demo
```bash
./scripts/demo_e2e.sh
```
Demonstrates:
1. Starting Customer (`:19101`), Payment (`:19102`), and Inventory (`:19103`) simulators.
2. Registering endpoints and dependency graph nodes/edges.
3. Capturing healthy baseline observations and saving a behavioural fingerprint.
4. Injecting undocumented rename drift (`name` -> `display_name`).
5. Detecting `SOFT_BREAKING` drift (`59/100`) and `UNPROTECTED` downstream blast radius (`2` nodes).
6. Synthesizing, validating, regressing, approving, and activating a pure-data `TransformOp` adapter.
7. Verifying payload recovery (`"name": "Ada Lovelace"`) and `FULLY_PROTECTED` impact (`0/100`).
8. Safe rejection of unrecoverable `required_field_removed` drift.
9. Tamper-evident hash-chained audit trail (`47` entries).

## 3. Interactive Browser Control Plane (`http://127.0.0.1:8080`)
Start the simulators and control-plane server in separate terminals:
```bash
cargo run -p arx-cli -- sim start
cargo run -p arx-cli -- serve --listen 127.0.0.1:8080 --allow-local-http
```
Open `http://127.0.0.1:8080`:
- Use the **Guided Academy** (`Start Guided Academy` on first visit or `Guided Academy` in the top bar) to walk through all 7 live missions.
- Explore **Dependency Topology** to pan/zoom/filter the interactive SVG graph and inspect node/edge provenance, drift highlighting, and adapter protection shields.

## 4. Interactive Terminal Workspace (`arx tui`)
```bash
cargo run -p arx-cli -- tui --allow-local-http
```
- Press `Enter` on the splash screen to open the 8-tab Ratatui workspace (`1–8` / `Tab` to switch views, `j/k` to select rows, `r` to refresh, `o` observe, `d` drift diff, `i` impact, `p` propose, `v` validate, `y` preview recovery, `q` quit).
