# SPL-23 batch 2: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo.

You are the same reviewer role as `docs/loop/reports/spl23-b2-review.md`, run as a fresh instance. Read it, then ledger row L39 and `docs/loop/reports/spl23-b2-fix1.md`.

1. Rerun your reproductions: P0 (the relocation), P1 (a big data cell, and a 4 MiB header cell), and P2-a, P2-b and P2-c. Keep each probe's peak memory under 2 GiB.
2. Try to bypass the new rules:
   - the basename list against calamine's actual path resolution: absolute targets, `./`, `../`, percent-encoding, and a target with no `xl/` prefix;
   - the event-length cap: CDATA, comments, processing instructions, a run split across a deflate boundary, attribute values, and many cells just under the cap;
   - the header cap.
3. **Cost.** Time to open and import a normal workbook, before and after this change.
4. **Test runtime.** The fix worker says the 257 MiB upload test takes about 9 s in debug. Is that acceptable, or should it use an injected budget?
5. **Gate:**
   - `docs/loop/gate.sh quick workbook_check oversized_workbook`;
   - `cargo test -p quark-core --locked`, the full run with integration tests. Report the totals.

**Report** `docs/loop/reports/spl23-b2-recheck1.md`: each finding marked `fixed` or `open`, any new findings ranked, and a verdict: `ship` or `fix`.
