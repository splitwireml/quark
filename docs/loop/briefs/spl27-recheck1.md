# SPL-27: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

You are the same reviewer role as `docs/loop/reports/spl27-review.md`, run as a fresh instance. Read it, then ledger row L75 and `docs/loop/reports/spl27-fix1.md`.

1. Check each P2 and nit is fixed.
   - **P2-1:** run the CI check's shell against fixtures (empty, `get-task-allow`, a `cs.*` exception, the sandbox) and confirm the exit codes.
   - **P2-3:** read the artifact patterns for all three legs.
   - **P2-4:** the lockfile has the integrity hash, and the SBOM lists svelte but not the tool itself.
2. Check the diff since the review for anything new.

**Gate:**
- `uv run pytest tests/test_release_packaging.py tests/test_ci_supply_chain.py -q`;
- `docs/loop/gate.sh quick`.

Keep it to about 15 minutes.

**Report** `docs/loop/reports/spl27-recheck1.md`: a verdict, `ship` or `fix`.
