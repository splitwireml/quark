# SPL-21 sort ties, step 5: fix round 2

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl21-recheck1.md` (finding SPL21-R3 P1, with its reproduction) and ledger row L27.

**R3:** the all-column tie-break terms in `relation/builder.rs` (around lines 180-183, and `relation/builder/sorts.rs`) inherit each column's collation. So under NOCASE, `A` and `a` still tie.

Make the appended tie-break terms total:
- order text-like columns by a binary comparison, for example `"col" COLLATE binary` if DuckDB 1.5.4 supports it, or a cast to BLOB. Check what 1.5.4 actually accepts;
- leave the user's own sort terms with their collation, so the user's sort is unchanged;
- if the tie-break term only needs to differ for VARCHAR columns, use the column types you already have.

Add the reviewer's NOCASE reproduction as a test: one page order across fresh engines, and the page agreeing with the display-SQL slice.

**Gate:**
- the quick gate from `docs/loop/briefs/spl21-fix1.md`, plus the new test;
- `cargo test -p quark-core --locked`;
- `QUARK_TEST_BACKEND=rust uv run pytest -q tests/test_backend.py`.

**Report** `docs/loop/reports/spl21-fix2.md`.
