# SPL-27: fix round 1

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl27-review.md` and ledger row L75, which is binding.

Fix P2-1 to P2-6 and N1 to N2, exactly as the review's fixes describe and L75 decides.
- **P2-1:** in the CI step **and** the pytest, an entitlements dict that isn't empty fails. Add a pytest that fails before your fix: a plist with `get-task-allow` must be rejected by the same check CI uses. Factor the check so pytest exercises the CI logic, if that's cheap.
- **P2-4:** add `@cyclonedx/cyclonedx-npm` at exactly 7.0.1 to `frontend` devDependencies. Run `npm install` to update the lockfile, and run the tool with `npx --no-install` in CI. Check that the SBOM still lists svelte and leaves out the tool itself.
- Keep the supply-chain tests green. A new devDependency must satisfy the exact-version test.

**Gate:**
- `uv run pytest tests/test_release_packaging.py tests/test_ci_supply_chain.py -q`;
- `docs/loop/gate.sh quick`;
- `npm --prefix frontend audit --audit-level=high`.

List the changed files, and use literal paths for cleanup.

**Report** `docs/loop/reports/spl27-fix1.md`.
