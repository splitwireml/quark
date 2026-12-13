# SPL-24, desktop core perf against the spec 9 caps: analysis and plan

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger row L104, which is binding.

**The issue (SPL-24).** The CTO: "efficiency is the main game". The spec 9 caps stay as written; a case within 5% of its cap passes. Misses at the parity exit (4-core Linux container, `perf_acceptance` medians):

| Case | Cap | Rust idle | Over |
|--|--|--|--|
| Stats, numeric column, filter on | 300 ms | 338 ms | 1.13x |
| CSV export, 2M rows | 5 s | 9.3 s | 1.86x |
| XLSX export, 1M rows | 15 s | 14.9 s (16.4 s under load) | edge |
| Workbook confirm, 100,000 x 10 | 3 s | 4.7 s | 1.56x |
| Spec 4.6 reshape steps | 750 ms / 60 ms / 5 ms | 2.2 s / 290 ms / 9–22 ms | 5 of 9 steps |

Near misses: histogram chart 0.81x, box chart 0.74x under load.

**Known leads:**
- Stats: the profile scan doesn't reuse the count and null cache; categorical stats run 2 scans, date stats 3 (exit deviation item 11).
- CSV export: streaming cut memory to 0.30x but time only 17%, so the writer or the query is the bound.
- XLSX: the writer holds the whole workbook while writing.
- Reshape misses match SP1's on that machine; may be the machine. Prove it, don't assume it.
- Plain sorted pages grow with width: 2M rows, sorted by a 50-value column, first page 15.8 ms at 8 cols vs 199 ms at 52 (12.6x). The sort carries every column; dedupe avoids it by sorting narrow rowids, LIMIT, then fetching payload (`dedupe::cached`). See `docs/loop/reports/spl21-tests.md` if present.
- Undeduped filtered pages (ledger L85 Q3) and selective numeric joins of 200–1000 keys, ~1.5x slower after `dynamic_or_filter_threshold = 1000` (L94).
- Workbook import (`docs/loop/reports/spl23-b2b-*.md`): each live workbook node holds 0.25–0.5 GiB; about 1 GB of heap stays dirty after staging, outside DuckDB; a 16,384-column sheet stages in ~16 s with 2.08 GiB resident; deleted workbook nodes leave their cache on disk.

**Docs:** `docs/plans/2026-10-13-rust-desktop-parity-perf.md` (Spec 9 summary, "Cases over their cap", "after L12") and `docs/plans/2026-10-13-rust-desktop-parity-exit-deviations.md` items 11, 38, 39. The harness is `crates/quark-core/tests/perf_acceptance/`. `docs/perf/spl22-plan.md` is a good model for the output.

**Task:** read-only on product code. You may add the `perf` Cargo profile from L104 (and only that) to measure. Write `docs/perf/spl24-plan.md`.
1. **Baselines on this Mac.** Run the spec 9 suite and the reshape steps, idle, in the `perf` profile. Say how you built it, and compare against the container figures. Measure the plain-sort width lead and the leads above that are cheap to measure. Report disk free before and after; keep at least 8 GiB free, and delete `target/perf` when done.
2. **Root causes.** For each case still over its cap here, and each lead: where the time or memory goes (`EXPLAIN ANALYZE`, writer timings, a sampling profile with `sample` or `cargo flamegraph` if available). Name the exact code paths.
3. **Options per cause,** with expected gain, cost and correctness risk. Check Python parity where behaviour would change.
4. **Recommendation:**
   - **Tasks,** ranked by gain over cost, each small enough for one commit, each with red tests to write: a `perf_acceptance` case that shows the gain and catches a regression, and a CI-runnable ratio or cap check where the number is stable enough.
   - **Out of scope or parked,** with the reason (for example, anything that needs Windows).
   - **Rulings** you need from the orchestrator, as numbered questions with your recommended default.

Keep the plan to about 3 pages, with numbers.

**Report:** the plan path and a summary, with `hc send`.
