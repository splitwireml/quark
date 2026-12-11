## Component design

Strict rule: follow Atomic Design for all UI work. Keep reusable primitives in atoms, compose them into molecules and organisms, and keep page-level composition in templates; do not duplicate or bypass existing components.

## Motion and interaction character

Aim for interfaces that feel living and breathing: a control should grow out of what the user just did rather than appear beside it. Prefer transforming an existing element over adding a new one — a button that becomes the field it opens, a list that reveals its rest in place, an action that answers where it was invoked. Keep it restrained: one authored moment per interaction, short easing, no motion that delays the task, and always a `prefers-reduced-motion` path. Do this wherever the interaction allows it, never as decoration added on top.

## Development loop

Coding work runs as a loop of fresh herdr workers (`hc`), one loop per task. The orchestrating session writes no code itself.

1. **Tests first.** A test worker writes failing tests for the task, plus the gate list: the exact test names the gate must run. Commit nothing yet.
2. **Code.** A code worker makes those tests pass without weakening them.
3. **Gate.** `docs/loop/gate.sh quick <filters>` runs the build, fmt, clippy and the gate tests. `docs/loop/gate.sh full` also runs the whole suite (Rust, pytest against Rust, frontend). Run the full gate at baseline, at the plan's midpoint and at the branch end.
4. **Review.** A review worker reads the diff and writes ranked findings (P0 to P2, each with a failure scenario) to `docs/loop/reports/`.
5. **Fix and recheck.** A fix worker addresses the findings. A fresh instance of the same reviewer template rechecks against its own findings file. Repeat until no P0 or P1 is left, then gate again.
6. **Commit.** One commit per task, its message starting with the issue ID.

Every round uses fresh workers. Continuity lives in files: the briefs in `docs/loop/briefs/`, one line per worker in `docs/loop/workers-log.md`, and every ruling (a default chosen, a scope call, a question answered) in `docs/loop/ledger.md`. Workers report to the orchestrator with `hc send`. They never start other agents and never touch Linear, git remotes or credentials.
