#!/usr/bin/env bash
# Gate for the development loop (see CLAUDE.md). macOS.
#   gate.sh quick [cargo-test-filter ...]   build, fmt, clippy, named core tests
#   gate.sh full                            everything CI's core, lint and frontend jobs run
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"  # rustup before Homebrew rust, so rust-toolchain.toml applies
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
