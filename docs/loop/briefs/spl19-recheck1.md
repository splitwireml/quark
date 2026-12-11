# SPL-19 desktop downloads, step 5: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report. You may read anything in the repo.

You are the same reviewer role as `docs/loop/reports/spl19-review.md`, run as a fresh instance. Read it, then `docs/loop/reports/spl19-fix1.md`.

1. Check that each of R1, R2, R3 and R4 is fixed. Rerun the reproductions.
2. Check the full uncommitted diff for anything the fix introduced, especially:
   - the per-run ownership record, and how it behaves under concurrency;
   - the filename-only payload;
   - the CI step change;
   - the new browser test harness (is it wired into a gate, or just a script?).
3. Gate:
   - `docs/loop/gate.sh quick download_`;
   - `cargo test -p quark --locked`;
   - `cd frontend && npm test && npm run check`.

**Report** `docs/loop/reports/spl19-recheck1.md`: each finding marked `fixed` or `open`, any new findings ranked P0, P1 or P2, the gates, and a verdict: `ship` or `fix`.
