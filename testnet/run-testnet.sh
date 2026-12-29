#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
GENESIS="${GENESIS_PATH:-$ROOT_DIR/testnet/genesis.json}"
RPC_PORT="${ETHREX_RPC_PORT:-8545}"
SCAN_PORT="${ETHREX_SCAN_PORT:-3000}"
DATADIR="${ETHREX_DATADIR:-memory}"

# Locate ethrex binary (explicit env -> PATH -> sibling ../ethrex checkout)
if [[ -n "${ETHREX_BIN:-}" ]]; then
  ETHREX="$ETHREX_BIN"
elif command -v ethrex >/dev/null 2>&1; then
  ETHREX="$(command -v ethrex)"
elif [[ -x "$ROOT_DIR/../ethrex/target/release/ethrex" ]]; then
  ETHREX="$ROOT_DIR/../ethrex/target/release/ethrex"
elif [[ -x "$ROOT_DIR/../ethrex/target/debug/ethrex" ]]; then
  ETHREX="$ROOT_DIR/../ethrex/target/debug/ethrex"
else
  echo "Error: ethrex binary not found." >&2
  echo "Install ethrex on PATH, set ETHREX_BIN=/path/to/ethrex, or run via Docker:" >&2
  echo "  docker compose -f docker-compose.testnet.yml up -d" >&2
  exit 1
fi

# Locate ethrex-scan binary
if [[ -n "${ETHREX_SCAN_BIN:-}" ]]; then
  SCAN="$ETHREX_SCAN_BIN"
elif command -v ethrex-scan >/dev/null 2>&1; then
  SCAN="$(command -v ethrex-scan)"
elif [[ -x "$ROOT_DIR/target/release/ethrex-scan" ]]; then
  SCAN="$ROOT_DIR/target/release/ethrex-scan"
elif [[ -x "$ROOT_DIR/target/debug/ethrex-scan" ]]; then
  SCAN="$ROOT_DIR/target/debug/ethrex-scan"
else
  echo "Building ethrex-scan..."
  (cd "$ROOT_DIR" && cargo build --release --bin ethrex-scan)
  SCAN="$ROOT_DIR/target/release/ethrex-scan"
fi

cleanup() {
  echo ""
  echo "Shutting down ethrex testnet & ethrex-scan..."
  [[ -n "${SCAN_PID:-}" ]] && kill "$SCAN_PID" 2>/dev/null || true
  [[ -n "${ETHREX_PID:-}" ]] && kill "$ETHREX_PID" 2>/dev/null || true
  wait 2>/dev/null || true
}
trap cleanup INT TERM EXIT

echo "================================================================"
echo "  ethrex Testnet (Chain ID 31338) + ethrex-scan"
echo "================================================================"
echo "  ethrex binary : $ETHREX"
echo "  genesis       : $GENESIS"
echo "  RPC endpoint  : http://127.0.0.1:${RPC_PORT}"
echo "  Explorer UI   : http://127.0.0.1:${SCAN_PORT}"
echo "  Pre-funded dev accounts (10,000 ETH each):"
echo "    0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266"
echo "    0x70997970C51812dc3A010C7d01b50e0d17dc79C8"
echo "    0x3C44CdDdB6a900fa2b585dd299e03d12FA4293BC"
echo "================================================================"

"$ETHREX" \
  --dev \
  --network "$GENESIS" \
  --http.addr 127.0.0.1 \
  --http.port "$RPC_PORT" \
  --http.api eth,net,web3,debug,txpool \
  --datadir "$DATADIR" &
ETHREX_PID=$!

# Wait for ethrex RPC to respond
for _ in $(seq 1 40); do
  if curl -fsS "http://127.0.0.1:${RPC_PORT}" \
    -H 'content-type: application/json' \
    -d '{"jsonrpc":"2.0","method":"eth_chainId","params":[],"id":1}' >/dev/null 2>&1; then
    break
  fi
  sleep 0.25
done

"$SCAN" \
  --bind "127.0.0.1:${SCAN_PORT}" \
  --ethrex-rpc "http://127.0.0.1:${RPC_PORT}" \
  --ethlambda-beacon "" \
  --poll-interval-ms 500 \
  --offline \
  "$@" &
SCAN_PID=$!

wait "$SCAN_PID"
