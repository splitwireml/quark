# SPL-25 #52 and #45: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report.

**Scope:** the uncommitted diff (`git diff`):
1. **#52:** `.github/workflows/ci.yml`. The `core` matrix (macOS, Windows, Ubuntu) now builds the frontend and runs `cargo clippy --workspace --all-targets`; the `lint` job keeps only fmt.
2. **#45:** visibility narrowing in `crates/quark-core/src/http/`. See `docs/loop/reports/spl25-vis-code.md` and `spl25-lint-code.md`.

Check:
- **The workflow on each OS:** Windows shell semantics for `npm ci && npm run build` (default shell pwsh), caching, apt packages on Ubuntu, and anything now lost from `lint`. Is `lint` worth keeping at all?
- **The visibility change:** does anything outside the crate (`src-tauri`, `src/bin`, `tests/`) still need an item that was narrowed? Is anything left wider than needed?

Run `docs/loop/gate.sh quick architecture`.

**Report** `docs/loop/reports/spl25-small-review.md`: ranked findings (P0, P1 or P2, each with a failure scenario and a fix), the gate result, and a verdict: `ship` or `fix`.
