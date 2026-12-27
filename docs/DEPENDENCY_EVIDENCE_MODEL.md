# Dependency Evidence Model — APIResilience-X (Phase 5)

Every `DependencyEdge` carries explicit provenance (`DependencyEvidenceKind`):
- `EXPLICIT_REGISTRATION`
- `OBSERVED_RUNTIME_ACCESS`
- `CONSUMER_CONTRACT`
- `ADAPTER_TRANSFORMATION`
- `TEST_FIXTURE`
- `MANUAL_DECLARATION`

Each edge records `confidence` (`[0.0, 1.0]`), `first_observed_ms`, `last_observed_ms`, `field_pointer`, and `note`. Edges with `confidence < 0.50` result in `ProtectionStatus::Unknown`, and endpoints with zero registered nodes report `blast_radius = 0` with `evidence_completeness = 0.0` rather than fabricating dependencies.
