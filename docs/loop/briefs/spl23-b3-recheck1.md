# SPL-23 batch 3: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo.

You are the same reviewer role as `docs/loop/reports/spl23-b3-review.md`, run as a fresh instance. Read it, then ledger row L58 and `docs/loop/reports/spl23-b3-fix1.md`.

1. Check that P1-1 and P2-1 are fixed, and that the SEC-8 notes are accurate.
2. Run the local debug self-test: `cd frontend && npm run dev`, then `QUARK_SELF_TEST=1 cargo run -p quark`.
3. Make sure the bundled CSP step can't pass vacuously, and isn't skipped in a bundled build: what does `tauri::is_dev()` return there?
4. Check the diff since the review for anything new. `desktop_csp` lost its `is_debug` parameter: check its callers.

**Gate:**
- `docs/loop/gate.sh quick http::serve::tests csp::tests`;
- `cargo test -p quark --locked`.

**Report** `docs/loop/reports/spl23-b3-recheck1.md`: each finding marked `fixed` or `open`, any new findings ranked, and a verdict: `ship` or `fix`.
