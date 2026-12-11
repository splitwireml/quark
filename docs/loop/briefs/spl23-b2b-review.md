# SPL-23 batch 2b, import memory: review

Read `docs/loop/briefs/_rules.md` first, including its disk rule. This review is **read-only** except your report and scratch files outside the repo.

**Scope:** the uncommitted diff, apart from `docs/loop`, but including `docs/security/threat-model.md` (SEC-18). Context: ledger rows L47 to L50, and the reports `docs/loop/reports/spl23-b2b-tests.md` and `spl23-b2b-code.md`, including its addendum.

Check:
1. **The N1 bound when scaled up.** The 2-row repro peaks at 0.51 GiB, but does the bound hold? Run the same shape with enough rows to cross the 2 GiB per-sheet text budget, for example 80 rows × 32 columns × 1 MiB. It must be rejected, and peak RSS must stay under 2 GiB. Also try the inline-string variant. Keep a watchdog at 2.5 GiB.
2. **Width.** Does the cap hit before any per-column allocation, everywhere: dimension refs, cell refs, merged cells, and `cols` definitions? Is checked parsing used on every path?
3. **The DuckDB `memory_limit`:** is it applied on the connection the import actually uses, and does it spill to the engine's temp directory, not the system temp?
4. **Accounting before cloning:** is the budget charged before each allocation, so one huge cell can't overshoot it by its own size?
5. **The SEC-18 write-up** is accurate.
6. **Regressions:** normal workbook import speed. Compare against `HEAD`, in debug, three runs each.

**Gate:**
- `docs/loop/gate.sh quick` with the filters from `docs/loop/reports/spl23-b2b-tests.md`;
- `cargo test -p quark-core --locked` (full).

**Report** `docs/loop/reports/spl23-b2b-review.md`: ranked findings, and a verdict: `ship` or `fix`.

**Addendum (L51, L52).** Since this brief was first written, the code also measures columns in bounded batches of 64. Also review that change: column order and types, correctness across batch edges, and cost on normal workbooks. The maximum-width sheet's 2.08 GiB RSS is accepted under L52, so don't reopen it unless you find a peak that isn't proportional to width.
