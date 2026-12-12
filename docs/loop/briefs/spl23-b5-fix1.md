# SPL-23 batch 5: fix round 1 (small)

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl23-b5-review.md` and ledger row L63, which is binding.

- **P2-1:** `error_class` returns the DuckDB error type (the first `<Word> Error` segment, for example `Conversion Error`) when the detail contains one. Otherwise it returns the first `:` segment, as now. Test the wrapped SQL, formula and filter cases.
- **P2-2:** remove the `dev:tunnel` script from `frontend/package.json`, and remove any documentation that mentions it.
- **P2-4:** make the Vite test assert that `server` has no `host` key at all. A regex on `vite.config.ts` is enough.
- **P2-3:** add the residual to SEC-7 in `docs/security/threat-model.md`, in one or two lines.

**Gate:**
- the quick filters from `docs/loop/reports/spl23-b5-tests.md`;
- `pytest tests/test_dev_servers.py`;
- `cargo test -p quark-core --locked`.

Before you finish, list every changed file from `git status --short`.

**Report** `docs/loop/reports/spl23-b5-fix1.md`.
