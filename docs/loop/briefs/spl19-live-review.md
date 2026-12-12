# SPL-19 live fix: review

Read `docs/loop/briefs/_rules.md` first. This review is **read-only**, apart from your report at `/Users/mali/Development/quark-macos/docs/loop/reports/spl19-live-review.md`.

**Work in** `/Users/mali/Development/quark-macos-baseline`, the SPL-19 branch at `39cff4b`. Its uncommitted diff is in `frontend/tests/live/flows-browser.mjs`. Ignore `docs/loop/gate.sh` there.

Context: `/Users/mali/Development/quark-macos/docs/loop/reports/spl19-live-fix.md`.

Decide:
1. **Harness or app?** Is "the harness was out of date" the right call? Clicking Export again within 2.4 s closes the Saved pane instead of starting a new export. Would a real user be blocked or confused by that? Consider `CLAUDE.md`'s interaction rules. A tiny app change might be the better answer, for example clicking the trigger while showing a result reopens the format choices.
2. **Test strength.** Does the harness change weaken any check? Is the `Downloaded <name>` text right for the browser path?
3. **Flakiness:** is the wait for auto-close reliable?

**Gate** (run in the baseline worktree): `PLAYWRIGHT_MODULE=$HOME/.cache/quark-pw/node_modules/playwright/index.mjs npm --prefix frontend run test:live`.

**Report:** findings ranked P0, P1 or P2, and a verdict: `ship` or `fix`.
