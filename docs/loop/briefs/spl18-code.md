# SPL-18, macOS desktop polish: code

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then:
- `CLAUDE.md`: Atomic Design is strict; Motion and interaction character;
- ledger rows L79 and L80, which are binding;
- `docs/loop/reports/spl18-tests.md`.

**Task:** make the red tests pass (5 unit, 1 Rust, 5 live) without weakening them. Keep the guard tests and the existing `panels` live pass green.
- **Find:**
  - `/sql/find` returns `total` and `match.ordinal`, as the tests specify, plus the Python parity from L80 if Python has the route. Measure the cost per L80.
  - In `CellFinder.svelte`, the counter lives inside the field ("2 of 3", "No matches"). Follow CLAUDE.md's motion rules: one short authored moment when the count changes, and a `prefers-reduced-motion` path.
  - Reuse the existing atoms. Create no new primitive if one already exists.
- **Chart:** persist the column choice and its siblings, following the existing dashboard persistence pattern (`quark.dashboards.v1` and `lib/dashboard.ts`), and don't create a parallel store. `resetVisualizeDraft()` must not wipe a saved choice for that View.
- **Formatting:** the thousands separator, the page box width and the upload line, as the tests define them.

**Gate:**
- the report's gate list: quick gate, `npm test`, `npm run check`, the live `polish` and `panels` passes after rebuilding the dev server;
- `cargo test -p quark-core --locked`.

List the changed files, and use literal paths for cleanup.

**Report** `docs/loop/reports/spl18-code.md`, including the Find count timing.
