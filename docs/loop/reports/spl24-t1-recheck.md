# SPL-24 T1 recheck

spl24-t1-recheck, 2026-12-12. Brief `docs/loop/briefs/spl24-t1-recheck.md`. Scope: the uncommitted diff outside `docs/loop`, against `spl24-t1-review.md` and ledger L106.

**Verdict: `ship`.** Every L106 item is fixed as ruled. Both mutations go red. The fix adds nothing wrong. Two P3 notes for the orchestrator are below.

## Findings vs L106

| Finding | Ruling | Status |
|--|--|--|
| P2-1 | Accept the deferral; test pending, then exact values from the follow-up | **Fixed.** `deferred_fractions.rs::undeduped_sorted_page_defers_fractions_then_follow_up_matches_inline`, on both routes. The fixture has 150k rows, sorted by `grp`, filtered to 4,000. `n`/`n100` come back `null` and the four NULL-free columns 0.0. The follow-up gives exact 0.25, and its columns equal an inline page over a 100k fixture with the same filtered rows. A later page reads the exact entry. **Extra mutation (mine):** with pre-T1 `stats.rs`/`service.rs` (HEAD), the test goes red at `:265` (`n` = 0.25 inline, expected `null`). So it pins the deferral. |
| P2-2 | Guard View uses the subquery shape and asserts that a source profile ran | **Fixed.** It uses `FROM (SELECT * FROM main.t) AS mutation_source` and `assert_eq!(source_profile_count(&engine), 1)`. |
| P2-3 | Two different filters on one engine run exactly one source profile | **Fixed.** `different_filters_reuse_one_source_profile` covers both routes: `id < 800`, then `id < 400`, with the count asserted after each. |
| P3-1 | Drop `_request` and its two call sites | **Fixed.** The parameter, the `QueryRequest` import and both `service.rs` arguments are gone. |
| P3-2 | Note it in the plan | **Done.** There is a new line under Parked in `spl24-plan.md`. |

## Mutations (rerun here, scratch worktree, now removed)

The scratch worktree was HEAD, then `git apply` of the crate/test diff, then the untracked `source_null_fractions.rs`.

1. **Source profile pointed at the raw cache table** (`source_stats(conn, "\"cache_0123456789abcdef\".main.data", …)`): `view_that_redefines_a_column_under_its_name_still_measures_it` goes **RED**, panicking at `source_null_fractions.rs:145` (the price fraction). The other two tests stay green, as expected. The guard is no longer vacuous.
2. **Source insert made a no-op** (`let _ = source_key;`): `different_filters_reuse_one_source_profile` goes **RED** at `:178`, `left: 2, right: 1` (dataset route). The other 14 tests in the three binaries stay green, so this test alone catches it.
3. (Extra) **Pre-T1 production code**: the P2-1 test goes **RED**, as described above.

The worktree was removed with `git worktree remove --force <literal path>`, then pruned. The scratch patch and file copies were deleted.

## New problems from the fix

None in the code. Two P3 process notes:

- **P3-a. The plan's T9 text is stale.** `spl24-plan.md:202` still says T9 defers "on undeduped pages" and calls for SPL-22 T4's red tests "for undeduped requests". L106 re-scoped T9 to unsorted filtered pages, after T2. The fix brief didn't ask for this edit, so it's the orchestrator's change to make before T9's brief.
- **P3-b. A shared `target/` makes stale test binaries (hazard, not a code defect).** My scratch worktree shared `CARGO_TARGET_DIR` with the repo. Afterwards, the repo's `cargo test --test deferred_fractions` ran the **scratch (pre-T1) build** and failed the P2-1 test 3/3 times. Cargo's fingerprints are by mtime, and workspace-member artifact hashes don't include the path. `touch`ing the changed files fixed it: 15/15 green. Any later mutation worker that shares `target/` should touch the restored files afterwards, or use its own target dir. The review's own scratch run may have left the same state behind. Also note that the gate's `deferred_fractions` filter matches test *names*, so it runs 1 test, not the binary's 10. The fix brief's separate `--test deferred_fractions` run covers the rest.

## Gate (repo tree, fresh build after the touch)

- `docs/loop/gate.sh quick features::pages::service::tests sorted_page_reports_source_fractions_and_measures_only_nullable_columns view_that_redefines_a_column_under_its_name_still_measures_it cached_dataset_sort_reuses_prewarmed_stats cached_sql_sort_reuses_prewarmed_stats deferred_fractions different_filters_reuse_one_source_profile undeduped_sorted_page_defers_fractions_then_follow_up_matches_inline`: **GATE PASSED**. fmt, clippy and architecture (11) passed, as did the page-service unit tests (20) and each named filter.
- `cargo test -p quark-core --locked --test source_null_fractions --test sort_stats --test deferred_fractions`: **15 passed** (3 + 2 + 10).
- `git diff --check`: clean.

## Housekeeping

Read-only on the repo, except this report. There were no commits, agents, remotes or release/perf builds. Disk is at 16 GiB free.
