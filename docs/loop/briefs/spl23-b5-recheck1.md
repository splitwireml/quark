# SPL-23 batch 5: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo.

You are the same reviewer role as `docs/loop/reports/spl23-b5-review.md`, run as a fresh instance. Read it, then ledger row L63 and `docs/loop/reports/spl23-b5-fix1.md`.

1. Check that P2-1, P2-2 and P2-4 are fixed, and that the P2-3 note is accurate.
   - For P2-1, rerun the wrapped SQL, formula and filter probes and read the logged class. It must not leak a value. For example, `Conversion Error` must not bring along the text after it.
2. Check the diff since the review for anything new.

**Gate:**
- the quick filters from `docs/loop/reports/spl23-b5-tests.md`;
- `pytest tests/test_dev_servers.py`;
- `cargo test -p quark-core --locked`.

Keep it to about 15 minutes.

**Report** `docs/loop/reports/spl23-b5-recheck1.md`: a verdict, `ship` or `fix`.
