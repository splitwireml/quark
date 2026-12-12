# SPL-20: fix round 1

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl20-review.md` (P2-1 to P2-3) and ledger row L78, which is binding.

Each fix needs a test that fails before it; mutation-check each one.
- **P2-1:** a Rust test that pins the streaming backstop's boundary, so a `>`/`>=` swap fails. Use a pure helper if that's easiest.
- **P2-2:** the Python export gets the same streaming backstop as Rust. Counting past the limit while writing answers 422, and no partial file is left behind. Test it with a seam, or with a non-deterministic query, whichever is simplest.
- **P2-3:** in the shared `tests/test_backend.py`, the no-partial-file assertion looks in the folder where each backend actually writes, so the assertion isn't vacuous on Rust.

**Gate:**
- `docs/loop/gate.sh quick`, with the filters from `docs/loop/reports/spl20-code.md`;
- its pytest commands for both backends.

List the changed files.

**Report** `docs/loop/reports/spl20-fix1.md`.
