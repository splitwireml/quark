#!/usr/bin/env bash
# spawn.sh <name> <template> <task>: start a herdr worker in this repo and deliver its task.
# Codex shows a "hooks need review" dialog at startup. Close it with Esc, never "trust all" (ledger L13), then send.
set -euo pipefail
name=$1 tmpl=$2 task=$3
cd "$(git rev-parse --show-toplevel)"
hc run --bg --name "$name" --cwd "$PWD" "$tmpl" "$task" >/dev/null
sleep 12
if hc read --lines 5 "$name" | grep -q 'trust all'; then
  hc keys "$name" esc >/dev/null; sleep 2
  hc send "$name" "$task" >/dev/null
fi
hc get "$name" | grep -o '"status":{[^}]*}'
