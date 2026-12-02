#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

export PATH="$HOME/.cargo/bin:$HOME/.laravel/bin:$PATH"
unset http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY

PORT="${PORT:-8001}"
REQUESTS="${REQUESTS:-2000}"
CONCURRENCY="${CONCURRENCY:-32}"
API_KEY="${FRAUD_GATEWAY_API_KEY:-dev-fraud-gateway-key}"

BIN_PATH=""
for candidate in \
  "$HOME/.cargo/build/laravel-rust/release/fraud-gateway" \
  "$ROOT_DIR/target/release/fraud-gateway"
do
  if [[ -x "$candidate" ]]; then
    BIN_PATH="$candidate"
    break
  fi
done

if [[ -z "$BIN_PATH" ]]; then
  cargo build --release
  for candidate in \
    "$HOME/.cargo/build/laravel-rust/release/fraud-gateway" \
    "$ROOT_DIR/target/release/fraud-gateway"
  do
    if [[ -x "$candidate" ]]; then
      BIN_PATH="$candidate"
      break
    fi
  done
fi

if [[ -z "$BIN_PATH" ]]; then
  echo "Release binary not found." >&2
  exit 1
fi

PAYLOAD_FILE="$(mktemp /tmp/fraud-gateway-bench-XXXXXX.json)"
SERVER_LOG="$(mktemp /tmp/fraud-gateway-bench-XXXXXX.log)"
SERVER_PID=""

cleanup() {
  if [[ -n "$SERVER_PID" ]]; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  rm -f "$PAYLOAD_FILE" "$SERVER_LOG"
}
trap cleanup EXIT

cat > "$PAYLOAD_FILE" <<'EOF'
{
  "external_tx_id": "bench-tx-001",
  "account_id": "bench-acc-001",
  "amount_cents": 4500,
  "currency": "USD",
  "merchant_category": "retail",
  "country_code": "ID",
  "device_id": "bench-dev-1",
  "ip_address": "10.0.0.1"
}
EOF

"$BIN_PATH" serve --port "$PORT" >"$SERVER_LOG" 2>&1 &
SERVER_PID=$!

for _ in $(seq 1 40); do
  if curl -sf "http://127.0.0.1:${PORT}/api/health" >/dev/null; then
    break
  fi
  sleep 0.25
done

if ! curl -sf "http://127.0.0.1:${PORT}/api/health" >/dev/null; then
  echo "Server failed to become healthy on port $PORT" >&2
  cat "$SERVER_LOG" >&2
  exit 1
fi

echo "Running benchmark: $REQUESTS requests, concurrency $CONCURRENCY on http://127.0.0.1:${PORT}/api/transactions/score"

if command -v oha >/dev/null 2>&1; then
  oha -n "$REQUESTS" -c "$CONCURRENCY" -m POST \
    -H "Content-Type: application/json" \
    -H "X-API-Key: $API_KEY" \
    -D "$PAYLOAD_FILE" \
    "http://127.0.0.1:${PORT}/api/transactions/score"
elif command -v hey >/dev/null 2>&1; then
  hey -n "$REQUESTS" -c "$CONCURRENCY" -m POST \
    -T "application/json" \
    -H "X-API-Key: $API_KEY" \
    -D "$PAYLOAD_FILE" \
    "http://127.0.0.1:${PORT}/api/transactions/score"
elif command -v ab >/dev/null 2>&1; then
  ab -k -l -n "$REQUESTS" -c "$CONCURRENCY" \
    -H "X-API-Key: $API_KEY" \
    -p "$PAYLOAD_FILE" \
    -T "application/json" \
    "http://127.0.0.1:${PORT}/api/transactions/score"
else
  echo "No benchmark tool (oha, hey, ab) found in PATH." >&2
  exit 1
fi
