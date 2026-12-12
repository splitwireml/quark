# SPL-22 T4b, prefetch keyed on the page's own request: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: `docs/loop/reports/spl22-t4-recheck.md` (P2-1 and P2-2), ledger row L98, and the reports `docs/loop/reports/spl22-t4b-tests.md` and `spl22-t4b-code.md`.

**Check:**
1. **Correctness.** Background pages and snapshots can no longer put rows from another query under the current page. Hunt for any path where `resultRequest` and `result` disagree. Check that legitimate prefetch still works: normal scrolling, scrolling after a filter, and after an undo. The prefetch must not stop working.
2. **The CI and gate wiring.** The live job runs the browser file on WebKit. SHA pins and the YAML guards hold. `gate.sh full` runs it. The step can't pass vacuously: an empty match, or a skipped test, must fail it.
3. **The tests** really fail without the fix. Mutate, run, then restore.

**Gate:**
- `docs/loop/gate.sh quick`;
- the browser file on WebKit;
- the frontend tests;
- `uv run pytest tests/test_ci_supply_chain.py -q`.

**Report** `docs/loop/reports/spl22-t4b-review.md`: ranked findings, and a verdict: `ship` or `fix`.
