# SPL-22 T4b, prefetch keyed on the page's own request: failing tests

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `docs/loop/reports/spl22-t4-recheck.md` (P2-1 and P2-2);
- ledger row L98, which is binding.

**Task:** write failing tests; change no production logic.
1. **A real-app browser regression,** in the style of `frontend/tests/null-fractions-browser.mjs`, which you may extend. Hold `previewJoinWorkspace` during a version restore, and in another case during `openDataset`. Scroll so that `fetchPageBackground` and `fetchSnapshot` fire. The old page must not get rows from the new query. It must fail today.
2. **Check whether `null-fractions-browser.mjs` passes on WebKit,** the engine the live job installs. Report the result; don't wire anything into the gate or CI yet.

**Gate list:** the commands.

**Report** `docs/loop/reports/spl22-t4b-tests.md`.
