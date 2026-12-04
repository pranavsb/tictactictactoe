#!/usr/bin/env bash
# Runs the game server locally and tests it end to end.
#   AWS Emulator (Docker, 127.0.0.1:9297) for DynamoDB
#   local gateway (127.0.0.1:8787) for the WebSocket API
#   cargo lambda watch (127.0.0.1:9000) for the real Lambda binary
# AWS Emulator can't yet serve WebSocket connections or run Rust Lambdas
# (its open issues 20261104T160000Z and 20261109T172143Z), so those two
# parts use local stand-ins that call the same handler code.
set -euo pipefail
cd "$(dirname "$0")/.."

TABLE=uttt-local
export TABLE_NAME="$TABLE"
GW_PID=""
LW_PID=""

cleanup() {
  [[ -n "$GW_PID" ]] && kill "$GW_PID" 2>/dev/null || true
  [[ -n "$LW_PID" ]] && kill "$LW_PID" 2>/dev/null || true
  scripts/emulator.sh stop
}
trap cleanup EXIT

echo "== start AWS Emulator"
scripts/emulator.sh start
# shellcheck disable=SC1090
source <(scripts/emulator.sh env)
acct=$(aws sts get-caller-identity --query Account --output text)
[[ "$acct" == "000000000000" ]] || { echo "not talking to the emulator (account $acct)"; exit 1; }

echo "== create table (same keys and TTL as the CDK stack)"
aws dynamodb create-table --table-name "$TABLE" \
  --attribute-definitions AttributeName=pk,AttributeType=S AttributeName=sk,AttributeType=S \
  --key-schema AttributeName=pk,KeyType=HASH AttributeName=sk,KeyType=RANGE \
  --billing-mode PAY_PER_REQUEST >/dev/null
aws dynamodb wait table-exists --table-name "$TABLE"
aws dynamodb update-time-to-live --table-name "$TABLE" \
  --time-to-live-specification Enabled=true,AttributeName=expiresAt >/dev/null

echo "== build and start local gateway"
cargo build -q -p game-server --bin local-gateway
./target/debug/local-gateway > /tmp/uttt-local-gateway.log 2>&1 &
GW_PID=$!
for _ in $(seq 1 30); do
  (exec 3<>/dev/tcp/127.0.0.1/8787) 2>/dev/null && break
  sleep 0.5
done

echo "== listeners (must be 127.0.0.1)"
ss -ltn | grep -E ':(8787|9297)\b' || true

echo "== smoke test"
cargo test -q -p game-server --test local_smoke -- --ignored --nocapture

echo "== Lambda binary: \$connect then \$disconnect events"
export PATH="$HOME/.local/bin:$PATH"
if command -v cargo-lambda >/dev/null; then
  cargo lambda watch --invoke-address 127.0.0.1 --invoke-port 9000 --bin game-server \
    > /tmp/uttt-lambda-watch.log 2>&1 &
  LW_PID=$!
  ev=crates/game-server/tests/events
  has_conn() {
    aws dynamodb get-item --table-name "$TABLE" \
      --key '{"pk":{"S":"CONN#LAMBDA-TEST-CONN"},"sk":{"S":"META"}}' --query 'Item.pk.S' --output text
  }
  for _ in $(seq 1 120); do
    cargo lambda invoke game-server --invoke-address 127.0.0.1 --invoke-port 9000 \
      --data-file "$ev/connect.json" >/dev/null 2>&1 && break
    sleep 2
  done
  [[ "$(has_conn)" == "CONN#LAMBDA-TEST-CONN" ]] || { echo "connect did not store the connection"; exit 1; }
  echo "connect stored CONN#LAMBDA-TEST-CONN"
  cargo lambda invoke game-server --invoke-address 127.0.0.1 --invoke-port 9000 \
    --data-file "$ev/disconnect.json" >/dev/null
  [[ "$(has_conn)" == "None" ]] || { echo "disconnect did not delete the connection"; exit 1; }
  echo "disconnect deleted it"
else
  echo "skipped: install cargo-lambda (pip install cargo-lambda)"
fi

echo "== stored items (seat tokens must be hashes)"
aws dynamodb scan --table-name "$TABLE" \
  --query 'Items[?starts_with(pk.S, `ROOM`)].{pk:pk.S,hostHash:hostHash.S,hostSide:hostSide.S,outcome:outcome.S}' --output table
echo "== OK"
