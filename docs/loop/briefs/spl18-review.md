# SPL-18, macOS desktop polish: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`. Context: `CLAUDE.md` (Atomic Design, Motion), ledger rows L79 and L80, and the reports `docs/loop/reports/spl18-tests.md` and `spl18-code.md`.

Check:
1. **Find:**
   - `total` and `ordinal` are correct, including wrap-around, multi-column ordering, NULLs, case and type casting. They must match the order Next actually visits.
   - Python and Rust agree. Run the parity tests, and spot-check by hand against both dev servers.
   - The count runs on the locked engine. Is its cost paid on every Next or only on a new search? Paying it on every keystroke is a finding.
2. **The counter UI:** it follows Atomic Design (no duplicated primitive, and it's placed at the right level) and the motion rules (one authored moment, short easing, a `prefers-reduced-motion` path, and it grows from the field rather than sitting beside it). It's accessible: does `aria-live` announce "2 of 3"?
3. **Chart persistence:**
   - the `quark.chart-drafts.v1` shape survives a View rename or delete, a missing column and a deleted project;
   - nothing grows without bound in localStorage;
   - `resetVisualizeDraft` still resets where it should.
4. **Formatting:**
   - grouping works under every locale; check `Intl` fallbacks;
   - the page box at six digits;
   - the upload line at 3px.
5. **Tests** aren't vacuous, and a live pass is stable when run three times.

**Gate:**
- `docs/loop/gate.sh full`, the branch-end full suite plus the live job, if the disk has more than 25 GB free. Check `df` first. Otherwise run the quick gate, `npm test`, and the live `polish` and `panels` passes, and say which you ran.

**Report** `docs/loop/reports/spl18-review.md`: ranked findings, and a verdict: `ship` or `fix`.
