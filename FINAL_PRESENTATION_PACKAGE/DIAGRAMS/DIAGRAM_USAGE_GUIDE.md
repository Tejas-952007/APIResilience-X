# Diagram Usage Guide — APIResilience-X

1. **`01_system_architecture.mmd`** -> **Slide 4 (Architecture)**: Shows the strict 6-crate acyclic Rust DAG (`arx-cli` wiring `arx-probe`, `arx-drift`, `arx-adapter`, `arx-store` through `arx-core`). Also rendered natively as editable shapes in `FINAL_PRESENTATION.pptx`.
2. **`02_recovery_lifecycle.mmd`** -> **Slide 5 (Core Feature Trace)**: Shows the 6-stage `name -> display_name` recovery workflow with fail-closed validation, regression, and human approval gates. Rendered natively in `FINAL_PRESENTATION.pptx`.
3. **`03_ecosystem_map.mmd`** -> **Slide 9 (Ecosystem Fit)**: Shows how Web Console, Ratatui TUI, CLI, Simulators, Audit Outbox, and Public HTTPS APIs connect to `arx` Core + SQLite WAL. Rendered natively in `FINAL_PRESENTATION.pptx`.
