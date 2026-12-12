# SPL-23 batch 2b: recheck round 2

Read `docs/loop/briefs/_rules.md` first, including its disk rule. This recheck is **read-only** except your report and scratch files outside the repo.

You are the same reviewer role as `docs/loop/reports/spl23-b2b-recheck1.md`, run as a fresh instance. Read it, then ledger row L55 and `docs/loop/reports/spl23-b2b-fix3.md`.

1. Rerun N1 (the 8-sheet repro, and the 4-sheet one), N2 (duplicate attributes) and P2-2 (SEC-18). Keep a 2.5 GiB footprint watchdog on each.
2. Look for anything else that resets or splits the per-import budget:
   - confirming sheets in separate requests;
   - re-opening a node;
   - cache rebuilds;
   - workspace mounts.
   For two imports in a row, just record the footprint: that's the SPL-24 watch item.
3. Check the full diff since recheck 1 for anything new.

**Gate:**
- `docs/loop/gate.sh quick` with the filters from `docs/loop/reports/spl23-b2b-tests.md`;
- `cargo test -p quark-core --locked` (full).

Keep it to about 30 minutes of probing.

**Report** `docs/loop/reports/spl23-b2b-recheck2.md`: each finding marked `fixed` or `open`, any new findings ranked, and a verdict: `ship` or `fix`.
