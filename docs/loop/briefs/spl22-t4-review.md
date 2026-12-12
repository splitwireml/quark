# SPL-22 T4, deferred null fractions: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, backend and frontend. Context: `docs/perf/spl22-plan.md` (Case 3, option 3b, and T4), ledger rows L83, L95 and L96, `CLAUDE.md`, and the reports `docs/loop/reports/spl22-t4-tests.md` and `spl22-t4-code.md`.

**Check:**
1. **Correctness first: the page must never show a wrong fraction, only a pending one.**
   - Stale follow-ups after a filter, key, sort or page change, including fast changes and out-of-order responses.
   - Cache keys: can a follow-up for one target fill another's cache?
   - Concurrent pages.
   - A column that's nullable in the source but has no NULLs in the kept rows.
   - The Python backend, which always sends inline.
   - Formula columns.
2. **Every reader of `null_fraction` handles `None`** (L96): Rust, the frontend, exports, charts, hide-by-null, the columns menu, sorting by null fraction, and anything else. List each one.
3. **The extra count probe:** small inline pages pay for it, as the report says. Can it be removed, or folded into an existing count (the page already computes the total)? Measure, and say what that would cost or save.
4. **The follow-up route:** 422 for a bad request, the same auth and Host guards as the page route, and no new attack surface (SEC-* in `docs/security/threat-model.md`).
5. **The frontend:** Atomic Design, the motion rule (one short transition, a reduced-motion path, the pending state in place), and the light and dark themes.

**Gate:**
- `docs/loop/gate.sh quick`, with the report's filters;
- the frontend tests;
- the width cases with `QUARK_PERF_WIDTH=ratio`;
- `uv run pytest tests/test_backend.py -q` on both backends.

**Report** `docs/loop/reports/spl22-t4-review.md`: ranked findings, each with a concrete failing input, and a verdict: `ship` or `fix`.
