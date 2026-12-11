# SPL-25 locks, step 5: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only**: do not edit any file except your report.

You are the same reviewer role as `docs/loop/reports/spl25-locks-review.md`, run as a fresh instance. Read that review, then the fix report `docs/loop/reports/spl25-locks-fix1.md`.

1. Check that **R1** is fixed in the current uncommitted diff: no unbounded joins, and every failure path releases the pause and fails within the bound.
2. Look again at the full diff (`git diff`) for anything the fix introduced.

Run `docs/loop/gate.sh quick catalog_is_free_while register_source source_path runtime::state::tests` yourself.

**Report** `docs/loop/reports/spl25-locks-recheck1.md`:
- R1 marked `fixed` or `open`, with evidence;
- any new findings (P0, P1 or P2, with a failure scenario);
- the gate result;
- a verdict: `ship` or `fix`.
