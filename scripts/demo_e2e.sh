#!/usr/bin/env bash
# APIResilience-X — Reproducible Judge Demo Script (Clean Setup -> Recovery & Rejection)
set -euo pipefail

WORK_DIR="${1:-/tmp/arx_demo}"
rm -rf "$WORK_DIR" && mkdir -p "$WORK_DIR"

echo "[1/9] Building arx CLI..."
cargo build -p arx-cli >/dev/null

ARX="./target/debug/arx --db-path $WORK_DIR/arx.db --audit-dir $WORK_DIR/audit"
$ARX migrate

echo "[2/9] Starting 3 simulated external services (Customer :19101, Payment :19102, Inventory :19103)..."
./target/debug/arx sim start \
  --customer-addr 127.0.0.1:19101 \
  --payment-addr 127.0.0.1:19102 \
  --inventory-addr 127.0.0.1:19103 >/dev/null 2>&1 &
SIM_PID=$!
trap "kill $SIM_PID 2>/dev/null || true" EXIT
sleep 1

echo "[3/9] Registering endpoints & dependency graph..."
$ARX endpoint register --id cust-user-1 --service customer --path /users/usr_1 --base-url http://127.0.0.1:19101 >/dev/null
$ARX endpoint register --id pay-1 --service payment --path /payments/pay_1 --base-url http://127.0.0.1:19102 >/dev/null
$ARX endpoint register --id inv-1 --service inventory --path /products/prod_1 --base-url http://127.0.0.1:19103 >/dev/null

$ARX dependency register node --id cust-user-1 --kind EXTERNAL_ENDPOINT --name "Customer GET /users/{id}" --criticality P0 --endpoint-id cust-user-1 >/dev/null
$ARX dependency register node --id crm-sync --kind APP_COMPONENT --name "CRM Sync Worker" --criticality P1 >/dev/null
$ARX dependency register node --id billing-svc --kind SERVICE_MODULE --name "Billing Service" --criticality P0 >/dev/null
$ARX dependency register node --id checkout-wf --kind WORKFLOW --name "Checkout Flow" --criticality P0 >/dev/null

$ARX dependency register edge --id e-crm --from crm-sync --to cust-user-1 --relation READS_FIELD --pointer /name --evidence EXPLICIT_REGISTRATION --confidence 1.0 >/dev/null
$ARX dependency register edge --id e-bill --from billing-svc --to cust-user-1 --relation READS_FIELD --pointer /email --evidence CONSUMER_CONTRACT --evidence-ref "contract-billing-v1" --confidence 1.0 >/dev/null
$ARX dependency register edge --id e-wf --from checkout-wf --to crm-sync --relation DEPENDS_ON --evidence MANUAL_DECLARATION --confidence 0.95 >/dev/null

echo "[4/9] Capturing baseline observations & fingerprint..."
for _ in 1 2 3; do
  $ARX observe --allow-local-http --endpoint-id cust-user-1 >/dev/null
done
$ARX fingerprint --endpoint-id cust-user-1 --limit 3 >/dev/null

echo "[5/9] Introducing undocumented rename drift (name -> display_name)..."
curl -sf -X POST http://127.0.0.1:19101/_sim/scenario -H "content-type: application/json" -d '{"scenario":"rename_name_to_display_name"}' >/dev/null
$ARX observe --allow-local-http --endpoint-id cust-user-1 >/dev/null
$ARX diff --endpoint-id cust-user-1 --limit 1 | grep -E "classification|impact_score|summary"

echo "[6/9] Running Dependency Impact Analysis (before adapter)..."
$ARX impact analyze --endpoint-id cust-user-1 --limit 1 | grep -E "overall_impact_score|blast_radius_count|node_id|protection_status"

echo "[7/9] Synthesizing, validating, regressing, approving, and activating adapter..."
cat > "$WORK_DIR/customer_schema.json" <<EOF
{"type":"object","required":["id","name","email"]}
EOF
ADP_ID=$($ARX adapter propose --endpoint-id cust-user-1 --limit 1 | python3 -c 'import sys,json; print(json.load(sys.stdin)["spec"]["adapter_id"])')
$ARX adapter validate --id "$ADP_ID" >/dev/null
$ARX adapter regress --id "$ADP_ID" --schema "$WORK_DIR/customer_schema.json" >/dev/null
$ARX adapter approve --id "$ADP_ID" --actor judge-demo >/dev/null
$ARX adapter activate --id "$ADP_ID" --actor judge-demo >/dev/null

echo "[8/9] Verifying recovery & re-running impact analysis..."
DRIFTED_JSON=$(curl -sf http://127.0.0.1:19101/users/usr_1)
$ARX adapter apply --endpoint-id cust-user-1 --json "$DRIFTED_JSON" | grep -E '"name"|"display_name"'
$ARX impact analyze --endpoint-id cust-user-1 --limit 1 | grep -E "overall_impact_score|blast_radius_count|protection_status"

echo "[9/9] Demonstrating safe rejection on unrecoverable drift (required_field_removed)..."
curl -sf -X POST http://127.0.0.1:19101/_sim/scenario -H "content-type: application/json" -d '{"scenario":"required_field_removed"}' >/dev/null
$ARX observe --allow-local-http --endpoint-id cust-user-1 >/dev/null
if $ARX adapter propose --endpoint-id cust-user-1 --limit 1 >/dev/null 2>&1; then
  echo "ERROR: unrecoverable drift should have been rejected!" && exit 1
else
  echo "PASS: unrecoverable required_field_removed drift safely rejected (no unsafe adapter synthesized)."
fi

echo "Demo completed cleanly. Audit entries: $(wc -l < "$WORK_DIR/audit/arx-audit.jsonl")"
