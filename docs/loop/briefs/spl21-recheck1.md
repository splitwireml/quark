# SPL-21 sort ties, step 5: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report. You may read anything in the repo.

You are the same reviewer role as `docs/loop/reports/spl21-review.md`, run as a fresh instance. Read that review, ledger rows L22 to L28 (`docs/loop/ledger.md`; L27 is the ruling for R1), and the fix report `docs/loop/reports/spl21-fix1.md`.

1. Check that SPL21-R1 and SPL21-R2 are fixed in the current uncommitted diff. Rerun your two reproductions.
2. Look again at the full `git diff` for anything the fix introduced. Check especially:
   - the all-columns tie-break: column types DuckDB can't order (STRUCT, LIST, MAP, BLOB?), NULL ordering, collisions with user sorts on the same column;
   - the `relation/builder/sorts.rs` extraction.
3. Gate: the quick gate from `docs/loop/briefs/spl21-fix1.md`, and `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl21-recheck1.md`: R1 and R2 each marked `fixed` or `open`, any new findings ranked P0, P1 or P2, the gates, and a verdict: `ship` or `fix`.
