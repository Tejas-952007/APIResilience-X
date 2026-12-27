#!/usr/bin/env bash
set -euo pipefail

mkdir -p /app/data /app/audit
/app/arx migrate
/app/arx sim start >/tmp/arx-sim.log 2>&1 &
sleep 1
exec /app/arx serve --listen "0.0.0.0:${PORT:-8080}" --allow-local-http
