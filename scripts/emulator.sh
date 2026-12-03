#!/usr/bin/env bash
# Starts or stops AWS Emulator in Docker, on 127.0.0.1 only.
#   scripts/emulator.sh start   # build image if needed, start, wait for health
#   scripts/emulator.sh stop
#   source <(scripts/emulator.sh env)   # point the AWS CLI and SDKs at it
# State lives in memory and is gone when the emulator stops.
set -euo pipefail
cd "$(dirname "$0")"

PORT="${EMULATOR_PORT:-9297}"
NAME="uttt-aws-emulator"
IMAGE="aws-emulator"
DIR="$HOME/.aws/emulator/$PORT"

env_lines() {
  cat <<EOF
export AWS_ENDPOINT_URL=https://127.0.0.1:$PORT
export AWS_SHARED_CREDENTIALS_FILE=$DIR/emulator_credentials
export AWS_CONFIG_FILE=$DIR/config
export AWS_CA_BUNDLE=$DIR/ca.pem
export SSL_CERT_FILE=$DIR/ca.pem
export AWS_EC2_METADATA_DISABLED=true
export AWS_DISABLE_HOST_PREFIX_INJECTION=true
export AWS_REGION=us-east-1 AWS_DEFAULT_REGION=us-east-1
unset AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN AWS_PROFILE
EOF
}

case "${1:-}" in
  start)
    arch=$(uname -m)
    docker image inspect "$IMAGE" >/dev/null 2>&1 || docker build -q --build-arg ARCH="$arch" -t "$IMAGE" emulator >/dev/null
    mkdir -p "$HOME/.aws/emulator"
    docker rm -f "$NAME" >/dev/null 2>&1 || true
    docker run -d --name "$NAME" --memory=2g --memory-swap=2g \
      --user "$(id -u):$(id -g)" -p "127.0.0.1:$PORT:$PORT" \
      -e HOME="$HOME" -v "$HOME/.aws/emulator:$HOME/.aws/emulator" \
      "$IMAGE" -p "$PORT" >/dev/null
    for _ in $(seq 60); do
      curl -sf --cacert "$DIR/ca.pem" "https://127.0.0.1:$PORT/__admin/health" >/dev/null 2>&1 && { echo "emulator ready on https://127.0.0.1:$PORT"; exit 0; }
      sleep 1
    done
    docker logs "$NAME" | tail -20
    echo "emulator did not become healthy" >&2
    exit 1
    ;;
  stop)
    docker rm -f "$NAME" >/dev/null 2>&1 || true
    ;;
  env)
    env_lines
    ;;
  *)
    echo "usage: $0 start|stop|env" >&2
    exit 2
    ;;
esac
