# SPL-27 fix round 2 (worker spl27-fix2)

**Result: R-N1 and R-N2 fixed. Gate green.**

## Changes

- **R-N1 (fail closed).** `.github/scripts/check-entitlements.sh` now runs `[ -r "$1" ] || { echo "::error::cannot read entitlements file: $1"; exit 1; }` before the `grep`. A missing, unreadable or absent argument exits 1. Mode stays `-rwxr-xr-x`.
- **R-N1 test.** `tests/test_release_packaging.py::test_ci_entitlement_check_fails_closed_when_the_file_is_missing` runs the script on a path that doesn't exist and expects a non-zero exit. It failed before the fix (exit 0) and passes after.
- **R-N2 (doc).** `docs/security/app-sandbox-evaluation.md:23` now reads "…recorded signature, and macOS may prompt…". The recheck's wording used "and" in place of the second "so"; a bare cut would leave "signature, macOS may prompt", which doesn't parse.

## Gate

- `uv run pytest tests/test_release_packaging.py tests/test_ci_supply_chain.py -q`: **80 passed** (79 before, plus the new test).
- Manual edge checks: nonexistent path → exit 1 with `::error::`; no argument → exit 1.

## Not done

- No cargo, no full gate (brief didn't ask).
- Commit mode is still unverified: the script is untracked, so the index mode `100755` can only be confirmed at commit time (`git ls-files --stage` after `git add`).
