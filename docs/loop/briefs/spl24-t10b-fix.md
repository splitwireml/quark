# SPL-24 T10b: security review fixes

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger row L126 (binding) and `docs/loop/reports/spl24-t10b-review.md`.

**Task:** make exactly L126's fixes; nothing else.
1. **P2-1, option (b):** an upload's private link lives in a per-engine folder on the uploads volume: `data/links/<engine uuid>/`.
   - The folder is created with the engine and removed when it drops, like `EngineSpill`. Reuse that type if you can, rather than copying it.
   - Stale `data/links/*` folders are removed at startup.
   - The engine's allowlist names the exact link paths (and `<link>.wal` for a database upload), never the upload.
   - Caches keep linking in the spill folder.
   - A failed link (no hard-link support) fails closed with a clear message that names the cause.
   - **Tests:**
     - data and cache folders on different roots, all upload kinds still open. Simulate it if a real second volume isn't available, and say how;
     - the links folder is removed on drop and cleared at startup;
     - T10b's breach tests stay green.
2. **P3-1:** `delete_source` drops kept joins whose `source_files` contain the deleted file. Add a test.
3. **P3-2:** an upload's response-cache fingerprint leaves out ctime; the user's own files keep it. Add a test: opening a second engine over an upload doesn't miss the node's cached stats.
4. **P3-3:** a doc comment on `link_private` about Windows read-only replace.
5. **P3-4:** `source_file` seals before linking. Add a test: an unsealed upload outside `uploads/` gets sealed when mounted.

**Gate:**
- the T10b code report's gate line, plus your new tests;
- `cargo test -p quark-core --locked`. The only red tests allowed are T10's, and those are now ignored, so everything should be green;
- `cargo clippy -p quark-core --all-targets --locked -- -D warnings`.

**Stage nothing and commit nothing.**

**Report** `docs/loop/reports/spl24-t10b-fix.md`.
