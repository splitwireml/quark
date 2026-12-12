# SPL-22 T4: recheck of the review fixes

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

Read `docs/loop/reports/spl22-t4-review.md`, ledger row L97 and `docs/loop/reports/spl22-t4-fix.md`.

**Check:**
- **The fixes:** P1-1, P2-1, P2-2, P2-4 and P2-5 are really fixed, and each new guard fails when its fix is removed. Mutate, run, then restore.
- **P1-1 again:** hunt for any other path where `result` changes without the recorded request changing with it, or the reverse. Look at undo and redo, mutations, version restore, opening a dataset, errors, and an aborted query.
- **P2-2's new probe:** the bounded rowid relation, `count(*)` plus `min(pos, 101)`. Its fractions must stay exact, above all at exactly 100 and 101 kept rows, with ties, and with formula columns. Its memory must stay bounded.
- **New problems:** look for anything new in the uncommitted diff, excluding `docs/loop`.

**Gate:**
- `docs/loop/gate.sh quick`;
- `cargo test -p quark-core --locked --test deferred_fractions`;
- the frontend tests;
- the width cases with `QUARK_PERF_WIDTH=ratio`.

**Report** `docs/loop/reports/spl22-t4-recheck.md`, with a verdict: `ship` or `fix`.
