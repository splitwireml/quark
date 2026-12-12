# SPL-24 T2, late rowid fetch for filtered, unsorted pages: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/perf/spl24-plan.md`: §1 (the what-if table), R2, and T2;
- ledger rows L104, L105 and L106, which are binding;
- `docs/loop/reports/spl24-t1-tests.md`, for how the width harness and its CI guard work. Note that its quick-gate line had an error: `gate.sh quick` takes test-name filters, not test-binary names.

**Task:** write T2's red tests exactly as the plan lists them; change no production logic.
- **Same rows:** on the 2M fixture with a filter (for example `qty > 10`) and no sort or dedupe, the pages at offset 0, offset 500k and the last page return exactly the rows the plain path returns today, in the same order. Capture today's rows as the expected values, or compare against a direct `LIMIT/OFFSET` query.
- **Plain path kept:** a live CSV (no cache), a source with a column named `rowid`, and a View that isn't row-wise all keep the plain path. Show it through captured SQL or a route probe, in the style of `tests/macro_routes.rs`.
- **Route taken:** a filtered, unsorted page on a cached dataset and on a row-wise `/sql` View takes the late-fetch route. This is red today.
- **Perf, `#[ignore]`, idle on this Mac in the perf profile:** the reshape deep page is at most 20 ms (the spec cap stays 60 ms), and the 52-column page at offset 1M is at most 30 ms.
- **CI:** that offset-1M page's 52/8 ratio is at most 4×, in debug, behind `QUARK_PERF_WIDTH`, named so the CI filter and its guard pick it up. Bump the guard count.

Confirm each red test fails for the right reason.

**Gate list:** the cargo commands that run these tests (use `--test <binary>` for whole binaries), and the perf commands.

**Report** `docs/loop/reports/spl24-t2-tests.md`.
