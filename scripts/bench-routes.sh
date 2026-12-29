#!/usr/bin/env bash
# Requests every page and API route N times, one at a time, and prints the status,
# body size, first-hit latency and p50/p95 of the rest in milliseconds.
# Usage: scripts/bench-routes.sh BASE_URL ADDRESS TOKEN TX [N]
set -euo pipefail
base=$1 addr=$2 token=$3 tx=$4 n=${5:-40}
block=$(curl -fsS "$base/healthz" | jq -r .head_block)

routes=(
  / /blocks "/block/$block" /txs "/txs?p=2" /txsPending /txsInternal
  "/tx/$tx" "/tx/$tx?tab=logs" "/tx/$tx?tab=state" "/tx/$tx?tab=internaltx" "/tx/$tx?tab=traces"
  "/address/$addr" "/address/$token" "/token/$token" "/token/$token?a=$addr" "/token/$token?tab=holders"
  /tokens /tokentxns /blobs /blocks_forked /charts /gastracker /beacon /simulate "/simulate?tx=$tx"
  /advanced-filter "/advanced-filter?address=$addr" "/export/address/$addr"
  /healthz /api/v1/stats /api/v1/blocks "/api/v1/blocks/$block" /api/v1/txs "/api/v1/txs/$tx" "/api/v1/txs/$tx/trace" "/api/v1/txs/$tx/state-diff"
  "/api/v1/address/$addr" "/api/v1/approvals/$addr"
  "/api?module=account&action=balance&address=$addr"
  "/api?module=account&action=txlist&address=$addr"
  "/api?module=account&action=tokentx&address=$addr"
  "/api?module=account&action=txlistinternal&txhash=$tx"
  "/api?module=logs&action=getLogs&address=$token&fromBlock=0&toBlock=latest"
  "/api?module=proxy&action=eth_blockNumber"
  "/v2/api?chainid=1&module=stats&action=ethprice"
)

printf '%-78s %4s %9s %8s %8s %8s\n' route code bytes first p50 p95
for route in "${routes[@]}"; do
  read -r code size first < <(curl -sS -o /dev/null -w '%{http_code} %{size_download} %{time_total}\n' "$base$route")
  config=$(for _ in $(seq "$n"); do printf 'url = "%s"\noutput = "/dev/null"\n' "$base$route"; done)
  curl -sS -w '%{time_total}\n' -K - <<<"$config" | sort -n |
    awk -v r="$route" -v c="$code" -v s="$size" -v f="$first" '
      { t[NR] = $1 * 1000 }
      END { printf "%-78s %4s %9s %8.2f %8.2f %8.2f\n", r, c, s, f * 1000, t[int((NR + 1) / 2)], t[int(NR * 0.95 + 0.999)] }'
done
