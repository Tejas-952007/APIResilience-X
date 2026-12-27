# G2. Worked Example: `name` → `display_name` Recovery

This walkthrough traces every step of recovering `cust-user-1` (`GET /users/usr_1`) when Customer API renames `name` to `display_name`.

---

## 1. Healthy Baseline & Fingerprint
Upstream returns:
```json
{
  "id": "usr_1",
  "name": "Ada Lovelace",
  "email": "ada@example.com",
  "tier": "enterprise"
}
```
`FingerprintBuilder` saves `/name` with `presence_ratio: 1.0`, `type_mask: STRING`, `format_tag: FreeText`.

## 2. Undocumented Upstream Change
Customer API switches to `rename_name_to_display_name` and returns:
```json
{
  "id": "usr_1",
  "display_name": "Ada Lovelace",
  "email": "ada@example.com",
  "tier": "enterprise"
}
```

## 3. Drift Evidence
`BehaviouralDriftEngine` compares the new observation against the clean baseline:
- `removed`: `["/name"]`, `added`: `["/display_name"]`
- `match_renames` pairs `/name` ↔ `/display_name` (`SoftBreaking`, `confidence = 0.95`, `impact_score = 59`, `RecommendedAction::GenerateAdapter`).

## 4. Proposal, Validation & Regression
1. **Proposal:** `AdapterSynthesizer` generates `RenameField { from_pointer: "/display_name", to_pointer: "/name" }` with `safety_class = Tier0Safe` and canonical `artifact_sha256`.
2. **Validation:** `validate_adapter_spec` confirms `artifact_sha256` matches and pointers are valid RFC 6901 paths → `VALIDATED`.
3. **Regression:** `RegressionEngine` tests the adapter against `{"type":"object","required":["id","name","email"]}` and baseline fixtures → `PASSED`.

## 5. Human Approval, Activation & Recovered Payload
An operator explicitly confirms **Approve** and **Activate** (attributed to `actor`, e.g. `tejas`). Calling `/api/adapters/apply` on the drifted payload produces:
```json
{
  "id": "usr_1",
  "name": "Ada Lovelace",
  "email": "ada@example.com",
  "tier": "enterprise"
}
```
Re-running `ImpactAnalysisEngine::analyze` drops `overall_impact_score` from `55` (`blast_radius_count: 2`) to `0` (`blast_radius_count: 0`, all downstream nodes `FULLY_PROTECTED`).
