# Ledger

Rulings made while working the Quark backlog on its own (from 2026-12-11). Each one gives the decision and why. Ali can overturn any of them.

| # | Date | Issue | Ruling | Why |
|--|--|--|--|--|
| L1 | 2026-12-11 | all | One working branch, `rust-desktop/macos-backlog`, cut from `rust-desktop/integration` at `763bfbc`, with one commit per task prefixed with the issue ID. | Ali asked for "a working branch". Integration holds the desktop code, and main lacks it. Commits can be split into per-issue PRs later. |
| L2 | 2026-12-11 | all | Route: skip Research and Interview. Executor: Claude Code. Mode: Live. Issues go Backlog → Ready → In Progress only when started. | Ali delegated the routing. Ideation and design are done, and no issue needs new or niche tech. Mode Live and the late move to Ready keep the Dispatcher from starting a second run. |
| L3 | 2026-12-11 | all | Finished issues stay In Progress with a `Handoff` comment. Nothing moves to Code Review or Done. | Code Review needs a PR, and a PR needs a push, which waits for Ali. |
| L4 | 2026-12-11 | all | Models: no Fable, and no Muse at all (simpler than stopping after 12-15). Opus max only for complex bugs and hard reviews. Tests on Claude (Haiku or Sonnet for simple work, Opus high for complex). Code on Codex (terra for atomic, sol for moderate). Review on Codex one step above the coder. | Ali's model rules, plus the herdr task-loop defaults. |
| L5 | 2026-12-11 | all | "Recheck with the same reviewer" means a fresh instance of the same reviewer template, given its earlier findings file. | Ali also asked for fresh workers every round. Its findings file gives the new instance continuity. |
| L6 | 2026-12-11 | all | Gate on macOS: fmt, clippy `--workspace --all-targets`, named tests. The full gate adds the core and Tauri tests, pytest against Rust and Python, and the frontend test, check and build. | It mirrors CI's core, lint and frontend jobs. The bundle and live jobs need CI runners. |
| L7 | 2026-12-11 | SPL-26 | Parked, left in Backlog. | Ali: Linux is parked. |
| L8 | 2026-12-11 | SPL-23 | Split it. Analysis and the non-signing patches go ahead now. Signing and notarization wait for Ali. | It needs the Apple Developer ID and notarization credentials. Agents touch no credentials. |
| L9 | 2026-12-11 | SPL-18 | Only the macOS items are done. `Categories=` and Ctrl+Q on Linux are parked. | Linux is parked. |
| L10 | 2026-12-11 | all | Gates that must reflect committed code (baseline, midpoint, end) run in a clean detached worktree, `../quark-macos-baseline`. Workers run one at a time in `../quark-macos`. | The first baseline compiled while the tests worker was editing, so it picked up the worker's unfinished seam. |
| L11 | 2026-12-11 | all | The target is a full desktop release: macOS, then Windows, then Linux. The triage gains a release plan. Sub-project 4's release basics that need no credentials (version scheme, icon, bundle config) join phase 1 after the backlog blockers. Windows-specific needs are listed for phase 2. | Ali's update of 2026-12-11. |
| L12 | 2026-12-11 | all | No Linear issues filed yet for sub-projects 3 and 4. They're listed in the triage's release plan, and get issues when their phase starts. | Filing ahead of the work adds noise. The plan keeps them visible. |
