# SPL-23 batch 2b: recheck round 1

Read `docs/loop/briefs/_rules.md` first, including its disk rule. This recheck is **read-only** except your report and scratch files outside the repo.

You are the same reviewer role as `docs/loop/reports/spl23-b2b-review.md`, run as a fresh instance. Read it, then ledger rows L53 and L54, and the reports `docs/loop/reports/spl23-b2b-fix1.md` and `spl23-b2b-fix2.md`.

1. **P1-1, under L54.** Run the N1 repros at 40 rows and 80 rows, plus a shape just under 256 MiB (about 8 rows × 32 × 1 MiB) and one just over. Use debug `quark-dev-server`, `/usr/bin/time -l`, and a 2.5 GiB footprint watchdog. Over budget must answer 422, and every case must peak under 2.5 GiB of footprint. Also run the inline-string variant.
2. **P2-1 and P2-2.** Rerun the row-overflow probes, and read the SEC-18 text.
3. **The 422 message:** clear, and correctly worded.
4. **Anything new** in the diff since your review.

**Gate:**
- `docs/loop/gate.sh quick` with the filters from `docs/loop/reports/spl23-b2b-tests.md`;
- `cargo test -p quark-core --locked`, the full run. Report the totals, including the integration tests.

**Report** `docs/loop/reports/spl23-b2b-recheck1.md`: each finding marked `fixed` or `open`, any new findings ranked, and a verdict: `ship` or `fix`.
