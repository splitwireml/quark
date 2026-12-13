# SPL-24 T10a: security review fixes

Read `docs/loop/briefs/_rules.md` first, including its disk rule, then ledger row L123 (binding) and `docs/loop/reports/spl24-t10a-review.md`.

**Task:** make exactly the T10a fixes L123 lists, and nothing else. Don't start T10 or T10b.
1. **P1-1:** `a_published_cache_can_still_be_marked_as_used` and `a_published_cache_is_evicted_and_imported_again` set file times through the shared `set_modified_time` helper (`engines/tests.rs:138`). Make it shareable, without duplicating it.
2. **P2-1:** in `cache_breaches`, record the link path from `duckdb_databases()` before the DETACH, then also try a read-write ATTACH of the link and a write through it. Prove it with the review's mutation (remove `seal(&partial)` from `import_workbook`): a workbook `cannot_write` test must go red. Then restore it.
3. **P2-2:** add a startup-seal test. Publish a cache, set it to 0644, start the worker (or call `remove_stray_partials`), and assert it's read-only. Prove it by removing the startup seal: the test goes red. Then restore it.
4. **P3-1:** delete the Windows fallback in `files::remove_file`, and point call sites back to `std::fs::remove_file`, or keep a thin wrapper if one is still needed for logging. Explain in the report.
5. **P3-2:** in `attach_alias`, always remove any existing name before `hard_link`, and drop the AlreadyExists special case.
6. **P3-4:** fix the stale comments: `engine.rs:61`, and `docs/plans/2026-10-02-rust-desktop-skeleton-design.md:134`. Add one line on T10a to the SEC-5 section of the threat model doc, if one exists.

**Gate:** the quick gate line in `docs/loop/reports/spl24-t10a-code.md`, then `cargo test -p quark-core --locked`. The only reds allowed are T10's two.

**Report** `docs/loop/reports/spl24-t10a-fix.md`, including both mutation results.
