# SPL-24 T10b, upload seal: security review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** the uncommitted diff, excluding `docs/loop`, including untracked tests. **Ignore three files:**
- `runtime/engine/tests/workbook_attach.rs`
- `tests/workbook_node_footprint.rs`
- `runtime/sources/tests/workbook.rs`

A separate CI-fix worker (L125) is editing those right now.

Context:
- ledger rows L120 and L122 to L125;
- the reports `spl24-t10a-review.md`, `spl24-t10a-recheck.md`, `spl24-t10b-tests.md` and `spl24-t10b-code.md`.

Threat model: an attacker gets one arbitrary DuckDB statement past the guard, inside any engine kind.

**Check:**
1. **Uploads can't be changed.** Probe on this Mac, from a flat node (live scan, and cached), a workspace (csv, xlsx, uploaded `.duckdb`) and a join (an uncached side):
   - `COPY … USE_TMP_FILE false` over the link and over the upload;
   - a read-write ATTACH of the link after DETACH;
   - `.wal`, `.wal.checkpoint` and `.wal.recovery` beside the link and beside the upload;
   - a file planted at a future link name;
   - the `link_private` temp name (`<name>.linking`): can SQL plant there, or race the rename?
   
   Any way to change bytes another engine reads is a P1.
2. **No allowlist names an upload or a cache any more.** List every `allowed_paths` and `lock_down_dirs` call site and what each one lists. The user's own in-place `.duckdb`/`.db` (PRE-1) is still listed: confirm that's unchanged and that nothing else is listed.
3. **R-1:** the same-key re-mount after eviction now works, and replacing a link that another query is reading is safe.
4. **Legitimate operations:**
   - upload, re-upload or replace of the same name;
   - delete, on Unix and on Windows by reasoning (std ≥1.86);
   - import and re-import;
   - export;
   - the startup seal of old uploads;
   - any route that wrote to an upload after arrival: is it now silently broken?
5. **Windows:** read the `#[cfg(windows)]` code, and cross-compile clippy for `x86_64-pc-windows-msvc` as the T10a review did (add the target, remove it after). Say what only CI can settle.
6. **The tests aren't vacuous:** in a scratch worktree, no-op the upload seal, and separately make `link_private` link the file directly instead of through the spill folder. Confirm the named tests go red, then remove the worktree.
7. **Disk and lifetime:** does each engine's link pin a deleted upload's space until the engine drops? Is that bounded?

**Gate:** the gate line in the T10b code report.

**Report** `docs/loop/reports/spl24-t10b-review.md`: findings ranked P1/P2/P3, and a verdict: `ship` or `fix`.
