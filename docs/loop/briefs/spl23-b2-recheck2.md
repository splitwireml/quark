# SPL-23 batch 2: recheck round 2

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo.

You are the same reviewer role as `docs/loop/reports/spl23-b2-recheck1.md`, run as a fresh instance. Read it, then ledger row L41 and `docs/loop/reports/spl23-b2-fix2.md`.

1. Rerun the P1 split-event reproductions, plus N2 and N3. Keep each probe's peak memory under 2 GiB.
2. Try to bypass the per-element cap:
   - nesting and malformed nesting, such as an unclosed `<c>`;
   - namespace prefixes (`x:c`);
   - self-closing tags;
   - a run split across a deflate boundary;
   - many elements each just under the cap. That case is N1's territory, so just note the numbers.
3. **The stricter counting.** It counts comments and processing instructions inside `<t>`. Does it reject any realistic workbook? Try one from LibreOffice or Excel if you can make one cheaply.
4. **`quick-xml`:** a direct `=0.41.0` dependency, the same version calamine already uses, so no new crate. Is that sound?
5. **Gate:**
   - `docs/loop/gate.sh quick workbook_check oversized_workbook`;
   - `cargo test -p quark-core --locked`, the full run. Report the totals.

N1 is out of scope: it's batch 2b (L41).

**Report** `docs/loop/reports/spl23-b2-recheck2.md`: each finding marked `fixed` or `open`, any new findings ranked, and a verdict: `ship` or `fix`.
