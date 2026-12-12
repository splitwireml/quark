# SPL-19 live: recheck round 1

Read `docs/loop/briefs/_rules.md` first. This recheck is **read-only**, apart from your report at `/Users/mali/Development/quark-macos/docs/loop/reports/spl19-live-recheck1.md`.

**Work in** `/Users/mali/Development/quark-macos-baseline`. Ignore `docs/loop/gate.sh` there.

You are the same reviewer role as `/Users/mali/Development/quark-macos/docs/loop/reports/spl19-live-review.md`, run as a fresh instance. Read it, then ledger row L46 and `/Users/mali/Development/quark-macos/docs/loop/reports/spl19-live-fix2.md`.

1. Check that both P2s are fixed. Rerun your delayed-consumer probe.
2. Check the full uncommitted diff for anything new:
   - focus handling after the reset;
   - the `aria` state;
   - the reduced-motion path;
   - timer leaks;
   - Escape still working;
   - no duplicated components.

**Gate:**
- `PLAYWRIGHT_MODULE=$HOME/.cache/quark-pw/node_modules/playwright/index.mjs npm --prefix frontend run test:live`;
- `cd frontend && npm test && npm run check`.

**Report:** each finding marked `fixed` or `open`, any new findings ranked, and a verdict: `ship` or `fix`.
