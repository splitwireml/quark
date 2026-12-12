# SPL-24 T10b: two last fixes

Read `docs/loop/briefs/_rules.md` first, then ledger row L128 (binding) and `docs/loop/reports/spl24-t10b-recheck.md` (R-1 and N-2).

**Task:** make these two fixes only. **Stage nothing and commit nothing.**
1. **R-1:** `remove_reading` (in `delete_source`) also drops kept joins whose `engine.uploads` contains the deleted file. Add a test from the recheck's probe: a join with a cached side, delete that side's source, and the join id no longer answers.
2. **N-2:** the startup links sweep removes only entries of `links/` whose names are 32 hex characters, and never the `links/` folder itself or any other entry. Add a test: a stray `links/notes.txt` and `links/mine/` survive startup, and a stale `links/<32-hex>/` is removed.

**Gate:**
- the T10b fix report's gate line, plus your new tests;
- `cargo test -p quark-core --locked`.

**Report:** one line with `hc send`.
