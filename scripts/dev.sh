#!/usr/bin/env bash
# Runs the whole game locally for hands-on testing:
#   AWS Emulator (DynamoDB)  127.0.0.1:9297
#   local game server        127.0.0.1:8787  (WebSocket, same handler as the Lambda)
#   web app (Vite dev)       127.0.0.1:5173
# Everything binds to 127.0.0.1. Ctrl+C stops it all. Game data is in memory only.
#
# From your laptop:  ssh -N -L 5173:127.0.0.1:5173 -L 8787:127.0.0.1:8787 <this host>
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
TABLE=uttt-local
export TABLE_NAME="$TABLE"
PIDS=()

cleanup() {
  for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null || true; done
  "$ROOT/scripts/emulator.sh" stop
}
trap cleanup EXIT INT TERM

scripts/emulator.sh start
# shellcheck disable=SC1090
source <(scripts/emulator.sh env)
aws dynamodb create-table --table-name "$TABLE" \
  --attribute-definitions AttributeName=pk,AttributeType=S AttributeName=sk,AttributeType=S \
  --key-schema AttributeName=pk,KeyType=HASH AttributeName=sk,KeyType=RANGE \
  --billing-mode PAY_PER_REQUEST >/dev/null
aws dynamodb wait table-exists --table-name "$TABLE"

cargo build -q -p game-server --bin local-gateway
./target/debug/local-gateway > /tmp/uttt-local-gateway.log 2>&1 &
PIDS+=($!)

(cd web && npm run -s wasm >/dev/null && npx vite --host 127.0.0.1 > /tmp/uttt-dev.log 2>&1) &
PIDS+=($!)

for _ in $(seq 1 60); do
  (exec 3<>/dev/tcp/127.0.0.1/5173) 2>/dev/null && (exec 3<>/dev/tcp/127.0.0.1/8787) 2>/dev/null && break
  sleep 1
done
echo "ready: web http://127.0.0.1:5173  game server ws://127.0.0.1:8787"
echo "logs:  /tmp/uttt-dev.log  /tmp/uttt-local-gateway.log"
wait
