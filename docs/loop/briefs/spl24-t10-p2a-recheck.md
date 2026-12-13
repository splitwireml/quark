# SPL-24 T10: P2-A recheck

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path.

**Scope:** `relation/describe.rs` in the uncommitted diff, plus anything that calls it.

Read:
- ledger row L132 (the ruling);
- `docs/loop/reports/spl24-t10-recheck.md` (P2-A, and the P3-1 probes);
- `docs/loop/reports/spl24-t10-p2a.md`.

**Check:**
- The behavior matches the EXISTS version exactly, on every P3-1 probe:
  - comments naming `memory`, `system` or `temp`;
  - a workspace's other aliases;
  - a database node;
  - a user file named `cache_<16 hex>`;
  - a view outside `current_database()`.
- Is `prepare_cached` safe across lockdown and engine reuse?
- In a scratch worktree, confirm the mutant turns the P3-1 test red, then remove the worktree.
- Is there anything new that's wrong?

**Gate:** the T10 fix report's gate line.

**Report:** one line with `hc send`, then `docs/loop/reports/spl24-t10-p2a-recheck.md`, with a verdict: `ship` or `fix`.
