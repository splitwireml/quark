# SPL-21 sort ties, step 5: recheck round 2

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only** except your report. You may read anything in the repo.

You are the same reviewer role as `docs/loop/reports/spl21-recheck1.md`, run as a fresh instance. Read it, then `docs/loop/reports/spl21-fix2.md`.

1. Check that **SPL21-R3** is fixed: rerun your NOCASE reproduction.
2. Check the full diff for anything else the binary `VARCHAR` tie-break affects:
   - non-VARCHAR text-like types (ENUM, UUID, JSON);
   - the user's own collated sorts staying unchanged;
   - dedupe.
3. Gate: the quick gate from `docs/loop/briefs/spl21-fix2.md`, and `cargo test -p quark-core --locked`.

**Report** `docs/loop/reports/spl21-recheck2.md`: R3 marked `fixed` or `open`, any new findings ranked P0, P1 or P2, the gates, and a verdict: `ship` or `fix`.
