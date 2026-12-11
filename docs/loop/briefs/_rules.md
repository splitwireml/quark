# Rules for every worker

- Repo: `/Users/mali/Development/quark-macos`, branch `rust-desktop/macos-backlog`. Stay inside the files your brief names, plus tests.
- Use rustup's toolchain: run `export PATH="$HOME/.cargo/bin:$PATH"` first (Homebrew's cargo 1.96 is earlier on PATH and fails).
- Gate: `docs/loop/gate.sh quick <test-name-filter> ...`. Full suite: `docs/loop/gate.sh full`, only when your brief asks for it.
- Never: commit, push, touch git remotes, Linear or credentials, start other agents, or weaken or delete existing tests to make yours pass.
- Rust follows the repo's existing style (feature folders, `pub(crate)` by default, tests in `tests.rs` beside the module). Read `docs/plans/2026-10-08-rust-desktop-parity-design.md` §2 and §4 before changing structure.
- Write your result to the report path in your brief. Then report with `hc send t1ct "<worker name>: done, <one line>, report <path>"`, or `"<worker name>: blocked, <question>"`. Report progress on long jobs the same way.
