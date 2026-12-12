# SPL-27: fix round 2 (tiny)

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl27-recheck1.md` (R-N1 and R-N2) and ledger row L76.

- **R-N1:** `.github/scripts/check-entitlements.sh` must exit non-zero when its input file is missing or unreadable. Add a pytest in `tests/test_release_packaging.py` that runs the script on a path that doesn't exist and expects a non-zero exit. It must fail before your fix.
- **R-N2:** cut the second "so" in `docs/security/app-sandbox-evaluation.md:23`, as the recheck says.
- Keep the script executable.

**Gate:** `uv run pytest tests/test_release_packaging.py tests/test_ci_supply_chain.py -q`.

**Report** `docs/loop/reports/spl27-fix2.md`.
