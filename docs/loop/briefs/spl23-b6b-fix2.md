# SPL-23 batch 6b: fix round 2 (small)

Read `docs/loop/briefs/_rules.md` first, then `docs/loop/reports/spl23-b6b-recheck1.md` (N1b) and ledger row L73, which is binding.

- **N1b:** in `check.rs` `parse`, fail with `WorkbookTooLarge` when an element name is longer than 1 KiB. Each test fails before the fix:
  - 990 nested elements with 1 MiB names are rejected;
  - a legal long-ish name (100 bytes) passes.
  - Measure the recheck's repro with the footprint watchdog: the footprint must stay low.
- **Also check** whether calamine or quick-xml keeps attribute keys or values in a way that could grow without bound across nesting. Report what you find. If there's a real path, bound it and test it.

**Gate:**
- `docs/loop/gate.sh quick` with the workbook filters;
- `cargo test -p quark-core --locked`.

Use literal paths for cleanup.

**Report** `docs/loop/reports/spl23-b6b-fix2.md`.
