#!/usr/bin/env bash
# Sends realistic activity to the private testnet: ether transfers, contract
# creations, token transfers, nested calls and a revert. Needs Foundry
# (`nix develop` provides it). The sender is account 0 of the
# public Foundry development mnemonic.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RPC="${ETHREX_RPC_URL:-http://127.0.0.1:${ETHREX_RPC_PORT:-8545}}"
ROUNDS="${1:-10}"
KEY="$(cast wallet private-key "test test test test test test test test test test test junk" 0)"
ALICE="0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266"
BOB="0x70997970C51812dc3A010C7d01b50e0d17dc79C8"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/src"
cp "$ROOT_DIR/contracts/TestToken.sol" "$work/src/"
printf '[profile.default]\nsrc = "src"\nout = "out"\n' > "$work/foundry.toml"

deploy() { (cd "$work" && forge create --offline --use "$(command -v solc)" --broadcast --json --rpc-url "$RPC" --private-key "$KEY" "$@" | jq -r .deployedTo); }
send() { cast send --json --rpc-url "$RPC" --private-key "$KEY" "$@" | jq -r .transactionHash; }

token="$(deploy src/TestToken.sol:TestToken --constructor-args "Test Token" TEST 1000000000000000000000000)"
router="$(deploy src/TestToken.sol:PaymentRouter)"
send "$token" 'approve(address,uint256)' "$router" 1000000000000000000000 >/dev/null

for _ in $(seq 1 "$ROUNDS"); do
  transfer="$(send "$BOB" --value 0.01ether)"
  token_transfer="$(send "$token" 'transfer(address,uint256)' "$BOB" 1000000000000000000)"
  nested="$(send "$router" 'pay(address,address,uint256)' "$token" "$BOB" 1000000000000000000 --value 0.001ether)"
done
# The gas limit is fixed because estimation refuses a call that reverts.
reverted="$(send --gas-limit 200000 "$token" 'transferFrom(address,address,uint256)' "$BOB" "$ALICE" 1 || true)"

jq -n --arg token "$token" --arg router "$router" --arg transfer "$transfer" --arg tokenTransfer "$token_transfer" \
  --arg nested "$nested" --arg reverted "$reverted" --arg sender "$ALICE" '$ARGS.named'
