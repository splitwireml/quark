# SPL-23 batch 6b, calamine and zip upgrade: failing tests

Read `docs/loop/briefs/_rules.md` first, then SEC-10 in `docs/security/threat-model.md`, ledger row L64 and `.cargo/audit.toml`.

**Task:** append failing tests to `tests/test_ci_supply_chain.py`, in its existing style; change no production files.
- `.cargo/audit.toml` ignores none of the `6b, L64` IDs: RUSTSEC-2026-0436, 0628, 0367, 0368, 0369, 0429, 0545, 0546, 0547 and 0548. One test, with the list of IDs in it.
- `crates/quark-core/Cargo.toml` pins calamine at 0.39 or later, rust_xlsxwriter at 0.105 or later, and zip at the fixed version. Find the first zip release that fixes all eight zip IDs from the RustSec advisory text in `~/.cargo/advisory-db`, if cargo-audit has fetched it. If you can't read the advisories, pin the test to the threat model's versions and say so.
- quick-xml stays pinned with `=`, whatever version calamine now uses. The Cargo.toml comment explains why: the SEC-3 check must parse exactly as calamine does.

**Report** `docs/loop/reports/spl23-b6b-tests.md`: the failure output, and the zip version you found.
