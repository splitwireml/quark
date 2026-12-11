# SPL-25 #45: narrow over-public items

Read `docs/loop/briefs/_rules.md` first, and ledger row L16. Context: deviation item 45 in `docs/plans/2026-10-13-rust-desktop-parity-exit-deviations.md`.

**Task:** `blocking`, `ApiJson` and the `http::deps` module are `pub` where `pub(crate)` would do (`crates/quark-core/src/http/deps.rs` and `http/mod.rs`). Narrow them to `pub(crate)`, along with anything else in `http::deps` that nothing outside the crate uses.

Check the real users first:
- `src-tauri`, `crates/quark-core/src/bin/*` and `crates/quark-core/tests/*` are outside the crate;
- anything they use must stay public, or be reached another way.

Don't change behaviour. Don't widen anything.

**Gate:** `docs/loop/gate.sh quick architecture`. This runs clippy `--workspace --all-targets`, which builds `src-tauri`, the bins and the integration tests, plus the architecture test.

**Report** `docs/loop/reports/spl25-vis-code.md`: each item narrowed, any item kept `pub` and why, and the gate tail.
