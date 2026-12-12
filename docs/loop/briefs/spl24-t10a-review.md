# SPL-24 T10a, cache seal: security review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including untracked tests. Context: ledger rows L120 and L122, and the reports `docs/loop/reports/spl24-t10-tests.md`, `spl24-t10a-tests.md` and `spl24-t10a-code.md`. This is a **security review**: assume an attacker who gets one arbitrary DuckDB statement past the guard, inside any engine kind (flat node, workspace, join, workbook node, database node).

**Check:**
1. **The seal holds.** Try to break it on this Mac, in a scratch probe, with these attacks:
   - a read-write ATTACH of the link, or of any other path the engine can name;
   - COPY or EXPORT over the link, or into the spill folder;
   - `.wal`, `.wal.checkpoint` and `.wal.recovery` beside the link and beside the cache;
   - a CHECKPOINT or FORCE CHECKPOINT;
   - a symlink, or a second hard link, planted in the spill folder;
   - `temp_directory` or spill tricks;
   - `read_blob` or `read_text` of other caches;
   - ATTACHing a file planted in the spill folder;
   - two engines sharing a spill folder;
   - the window between creating the link and attaching it.
   
   Any way to change the bytes another engine reads is a P1.
2. **Races and lifecycle.**
   - Sealing before the rename: could a crash leave a writable published file?
   - The startup seal of old caches.
   - Eviction or delete while links exist: on Unix the inode lives on, so is that fine?
   - The Windows `remove_file` clear-and-retry window.
3. **Legitimate writers:** publish, touch, eviction, re-import, delete. Are they all intact? Is anything now silently failing, like `touch` logging at debug level?
4. **Windows reasoning.**
   - `CreateHardLinkW` with a read-only source.
   - `remove_dir_all` on read-only links.
   - The `#[cfg(windows)]` code, which wasn't compiled here: read it carefully for compile errors.
   
   Give your best evidence (std or Win32 documentation, Rust issues), and say plainly what only CI can settle.
5. **SEC-5 and SEC-6 are not weakened anywhere.** The allowlists are now smaller; confirm nothing else was widened.
6. **The tests aren't vacuous:** in a scratch worktree, no-op the seal and confirm that `an_engine_cannot_reopen_its_cache_link_for_writing` goes red. Then remove the worktree.
7. **The user's own `.duckdb` `.wal` note** in L122: rate it.

**Gate:** the quick gate line in the code report.

**Report** `docs/loop/reports/spl24-t10a-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
