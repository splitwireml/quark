#!/usr/bin/env bash
# Gate for the development loop (see CLAUDE.md). macOS.
#   gate.sh quick [cargo-test-filter ...]   build, fmt, clippy, named core tests
#   gate.sh full                            everything CI's core, lint, frontend and live jobs run
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"  # rustup before Homebrew rust, so rust-toolchain.toml applies
export CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}"  # incremental caches fill this disk (ledger L37)
cd "$(git rev-parse --show-toplevel)"
mode=${1:-quick}; shift || true
step() { printf '\n== %s\n' "$*"; }
[ -f frontend/dist/index.html ] || { step "frontend build (needed by src-tauri)"; (cd frontend && npm ci --silent && npm run build); }
step fmt;    cargo fmt --all --check
step clippy; cargo clippy --workspace --all-targets --locked -- -D warnings
if [ "$mode" = full ]; then
  step core tests;   cargo test -p quark-core --locked
  step tauri tests;  cargo test -p quark --locked
  step pytest/rust;  uv sync --frozen -q && QUARK_TEST_BACKEND=rust uv run pytest -q
  step pytest/python; uv run pytest -q
  step frontend;     (cd frontend && npm ci --silent && npm test && npm run check && npm run build)
  # CI's live job (ledger L40). Playwright is installed outside the repo, as CI does.
  step live
  PW="${QUARK_PW_DIR:-$HOME/.cache/quark-pw}"
  [ -d "$PW/node_modules/playwright" ] || npm install --no-save --silent --prefix "$PW" playwright@1.56.1
  npx --prefix "$PW" playwright install webkit >/dev/null
  cargo build -p quark-core --bin quark-dev-server --locked
  PLAYWRIGHT_MODULE="$PW/node_modules/playwright/index.mjs" npm --prefix frontend run test:live
else
  step architecture; cargo test -p quark-core --locked --test architecture
  for f in "$@"; do
    step "test $f"
    out=$(cargo test --workspace --locked -- "$f" 2>&1) || { printf '%s\n' "$out"; exit 1; }
    printf '%s\n' "$out" | grep -E '^test |test result' || true
    # A filter that matches no test name passes silently in cargo; treat that as a gate failure.
    printf '%s\n' "$out" | grep -qE '^test .* \.\.\. ok$' || { echo "filter '$f' matched no passing test"; exit 1; }
  done
fi
step GATE PASSED
