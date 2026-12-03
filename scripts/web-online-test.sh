#!/usr/bin/env bash
# Browser test of online rooms against the local game server.
#   AWS Emulator (DynamoDB) + local gateway on 127.0.0.1:8787 + the built web app.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
TABLE=uttt-local
export TABLE_NAME="$TABLE"
GW_PID=""

cleanup() {
  [[ -n "$GW_PID" ]] && kill "$GW_PID" 2>/dev/null || true
  "$ROOT/scripts/emulator.sh" stop
}
trap cleanup EXIT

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
GW_PID=$!
for _ in $(seq 1 30); do
  (exec 3<>/dev/tcp/127.0.0.1/8787) 2>/dev/null && break
  sleep 0.5
done

cd web
ONLINE=1 npx playwright test e2e/online.spec.ts --project=desktop
