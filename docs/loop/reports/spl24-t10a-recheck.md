# SPL-24 T10a recheck: security (L123)

Worker: spl24-t10a-recheck. Read-only, apart from this report.

**Verdict: ship.** All six fixes L123 asked for are in and work as ruled. Both mutants turn their named tests red. No code left unseals a shared inode. The remaining `#[cfg(windows)]` code passes clippy for `x86_64-pc-windows-msvc`. The P3-2 fix closes the planted-file attach, but it adds one narrow regression, rated P3 (R-1): the mount fails closed and works again on retry. It doesn't block the ship.

Scope: the uncommitted diff outside `docs/loop`, untracked tests included.

## Each finding against L123

| Finding | L123 ruling | Status |
|--|--|--|
| P1-1 | The two columnar tests use the Windows-safe `set_modified_time` | **Fixed.** The helper moved verbatim to `state/fixtures.rs` as `pub(crate)`. There is one copy, and the old one in `engines/tests.rs` is gone. `a_published_cache_can_still_be_marked_as_used` and `a_published_cache_is_evicted_and_imported_again` both call it. On non-Windows it now opens `read(true)`, not `write(true)`. That is required, because a sealed file refuses a write open, and the owner may still `futimens` it. |
| P2-1 | `cache_breaches` also tries a read-write ATTACH of the link after DETACH | **Fixed.** Before the DETACH, `cache_seal.rs:159-162` reads the link path from `duckdb_databases()`. After it, `ATTACH <link> AS rw_link` and `DELETE …; CHECKPOINT rw_link` must each be refused. `own` comes from `cache_alias`, which falls back to `quote_ident("cache_<16>")`, the same spelling the lookup compares against, so the link is found for every engine kind. The workbook node has nothing attached at that point, so it skips the check. |
| P2-2 | Startup-seal test | **Fixed.** `startup_seals_a_cache_published_before_the_seal` publishes, clears the read-only flag, starts the worker, and asserts it is read-only again. The `#[allow(clippy::permissions_set_readonly_false)]` is scoped to that test. |
| P3-1 | Delete the Windows unseal fallback | **Fixed.** `files.rs` has no fallback and no wrapper. `remove_with_retry`, `remove_partial` and `evict` call `std::fs::remove_file`. |
| P3-2 | Always replace the link name before `hard_link` | **Fixed.** `attach.rs:43` does `let _ = fs::remove_file(&link)` before `fs::hard_link`, and the AlreadyExists arm is gone. Probe A below confirms it. See R-1 for the side effect. |
| P3-4 | Stale comments | **Fixed.** The `engine.rs` `caches` doc, the skeleton design §5.4, and a SEC-5 paragraph in the threat model. All three are accurate. |

## Mutants (scratch worktree, now removed)

The scratch worktree was a copy of this tree. It had one change: a probe-only `recheck-probe` feature, so its artifacts didn't overwrite the main tree's test binary. That is the T10a review's process note. Each mutant was restored and diffed back against the main tree before the next one ran.

| Mutant | Result |
|--|--|
| `seal(&partial)` in `import_workbook` replaced by `Ok(())` | `workspace_cannot_write_an_attached_workbook_cache` **red**, 4 breaches: "the link after DETACH: `ATTACH '…/duckdb-tmp/<uuid>/<key>.duckdb' AS rw_link` succeeded" and "a write through the link: `DELETE FROM rw_link.main."Sales"; CHECKPOINT rw_link` succeeded", among them. The other five seal tests stayed green, which is expected: their caches come from the flat importer. |
| Startup `seal(&path)` in `remove_stray_partials` replaced by `Ok(())` | `startup_seals_a_cache_published_before_the_seal` **red** at `cache_seal.rs:372`. The other six stayed green. |

## Does any path still unseal a shared inode?

**No.**
- The only `set_permissions` or `set_readonly` call outside tests is `files::seal` (`files.rs:30-31`), and it only ever sets read-only.
- Every delete now goes through std's `remove_file`. In std 1.97.1 on Windows, that falls back to a POSIX delete with `FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE`, which removes the name and never clears the attribute. Where that delete isn't supported, the call fails. `remove_with_retry` then logs and leaves the file, and the `let _` in `attach_alias` turns it into a fail-closed "could not link the cache". In both cases the inode stays sealed.
- `remove_dir_all` (the `EngineSpill` drop) is unchanged from the review: it uses POSIX delete with ignore-readonly, or fails and leaves the folder behind.

**Windows compile and lint.** Two `#[cfg(windows)]` blocks remain:
- `ColumnarKey::touch`: the Windows arm is unchanged, and the `not(windows)` arm is now `read(true)`.
- `fixtures::set_modified_time`: moved verbatim from code that Windows CI already built, with the same `read(true)` change.

I compiled both verbatim in a standalone crate, together with `seal`, the new `attach_alias` link logic and the startup test's `#[allow]` pattern, under the workspace's lint table and `clippy.toml`. `cargo clippy --all-targets -- -D warnings` was clean for `x86_64-pc-windows-msvc` and for the host. I added the target for this and removed it afterwards.

## `attach_alias` replace: races and TOCTOU

The only code that can write to the link's folder is the engine's own SQL. Other engines' SQL can't reach it, as the review's Check 1 showed: `allowed_directories` is per engine, and `..` is collapsed. `file`, the source of `hard_link`, lives in `columnar/`, which no SQL can reach. SQL can't create symlinks or hard links. The possible interleavings, with the engine's own reader connections running SQL in parallel with a mount:

- **SQL plants a file between `remove_file` and `hard_link`.** `hard_link` fails with AlreadyExists, and the mount fails closed with "could not link the cache".
- **SQL replaces the link between `hard_link` and `ATTACH`**, for example with a default COPY, which writes a temp file and renames it over the link. The engine then attaches its own planted file. It can only rename over the name: the shared inode is sealed and keeps its bytes. That is P3-2's existing reach, inside one engine whose SQL can already redefine its own views.
- **SQL detaches the alias and attaches a planted database under the name `cache_<key16>`.** `ATTACH IF NOT EXISTS` is then a no-op, and the views read the planted data. The reach is the same: inside that engine only.
- **SQL plants a directory at the link name** (COPY … PARTITION_BY). `remove_file` fails and `hard_link` fails, so the mount fails closed.

No interleaving lets an engine change what another engine, or the cache, holds. **Probe A** checks the direct case. In a workspace, SQL created a database at `<spill>/<key_b>.duckdb` holding `'planted'`, and then source B was mounted. B read its real rows (`{'secret': sibling data}`), not the planted row. Before the fix, this probe read `planted`.

## New problems from the fix

### R-1 (P3): a second mount of the same key now fails if the cache was evicted in between

- **Where:** `mount/attach.rs:43-44`. The unconditional `remove_file` deletes the working link before `hard_link` tries to recreate it from `file`.
- **Failure scenario (Probe B, reproduced):**
  1. A workspace has sources A and B over the same file, which therefore share one key.
  2. A is mounted.
  3. The cache file goes, through eviction after a later import.
  4. B is mounted.
  5. `remove_file` deletes A's link, and `hard_link` fails: "could not link the cache: No such file or directory (os error 2)".
  6. `mount_sources` drops the workspace and returns the error.

  Before the fix, the AlreadyExists arm reused the link. Before T10a, `ATTACH IF NOT EXISTS` was a no-op. Both succeeded.

  On Windows file systems without POSIX delete, the same failure follows for any same-key re-mount while the link is attached: the name stays delete-pending. That doesn't apply on windows-latest NTFS.
- **Why only P3:** it fails closed, and nothing leaks or unseals. Mounting touches the cache, so LRU eviction picks it last, and T7 deletes keep a cache while any source still uses it. The retry reopens the workspace with only ready caches, so B mounts by scan.
- **Optional fix, about three lines:** in `attach_alias`, return early when `alias` is already in `duckdb_databases()`, before touching the link. `ATTACH IF NOT EXISTS` would make the attach a no-op in that case anyway. The early return gives up nothing: an alias the engine's own SQL re-pointed is already within P3-2's reach.

Nothing else new. `EngineSpill::path`, `pub(crate) mod tests` in `engine.rs` (needed because the join tests use the `cache_seal` helpers) and the `read(true)` changes are all correct.

## Gate

`docs/loop/gate.sh quick cannot_write cannot_reopen lockdown a_published_cache deleting_ cache_shared_with_another_source_survives_a_delete evicted_cache_is_imported_again import_matches_live_view node_engine_lists_sheets_as_tables eviction_removes_least_recent_over_cap two_workbook_nodes_on_one_key_read_one_cache join_engine cache_seal joins deleting_a_workbook_node leftover_partial_is_ignored mounting_touches_the_cache_file workspace_allow_list_is_exact startup_seals`: **GATE PASSED**.
- fmt, clippy `-D warnings` and architecture (11 tests) are green.
- Passing tests per filter: cannot_write 5, cannot_reopen 1, a_published_cache 2, deleting_ 6, cache_shared… 1, evicted… 1, import_matches_live_view 1, node_engine_lists… 1, eviction_removes… 1, two_workbook_nodes… 1, join_engine 7, cache_seal 4, joins 17, deleting_a_workbook_node 3, leftover_partial_is_ignored 1, mounting_touches… 1, workspace_allow_list_is_exact 1, startup_seals 1. lockdown also passed: the gate fails any filter that matches no passing test.
- The library has 583 tests, as the fix report gives (581 + 1 + 1). This run used the main tree's build, not the probe build, which had 585.

## Housekeeping

- The scratch worktree is removed (`git worktree list` shows no scratch entry).
- The standalone Windows probe crate is deleted, and the `x86_64-pc-windows-msvc` target is removed: only `aarch64-apple-darwin` is installed.
- The `recheck-probe` feature build left quark-core artifacts under a separate hash in `target/`. They are disposable, and the next `cargo clean -p quark-core` drops them.
