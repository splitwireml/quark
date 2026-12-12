# SPL-23 batch 2b: fix round 1

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then `docs/loop/reports/spl23-b2b-review.md` (its findings and repros) and ledger row L53, which is binding.

Fix the following, each with a test that fails before your fix where practical:
- **P1-1:** in `stage_sheet_within`, call `appender.flush()` each time 64 MiB of text has been appended since the last flush.
  - Add a test seam that proves the flush happens, for example a flush counter with a small injected threshold.
  - **Measure** the reviewer's 40-row and 80-row N1 repros through debug `quark-dev-server` with `/usr/bin/time -l`, recording RSS **and** peak footprint, with a 2.5 GiB footprint watchdog. The target is a peak footprint under 2.5 GiB.
  - If it's missed, set the import `memory_limit` to 1 GiB, measure again, and report both.
- **P2-1:** checked row parsing in the preflight, per the review's list. One test each.
- **P2-2:** correct SEC-18 in `docs/security/threat-model.md`, per the review.
- **P2-3:** only if it's one line (L53).

**Gate:**
- `docs/loop/gate.sh quick` with the filters from `docs/loop/reports/spl23-b2b-tests.md`;
- `cargo test -p quark-core --locked` (full).

Clean up your scratch when you're done.

**Report** `docs/loop/reports/spl23-b2b-fix1.md`, including the RSS and footprint table.
