# SPL-23 b6b tests

Added to `tests/test_ci_supply_chain.py` (no production files touched):
- `test_cargo_audit_no_longer_ignores_the_calamine_and_zip_advisories` (all 10 IDs)
- `test_core_dependency_is_at_the_fixed_version[calamine|rust_xlsxwriter|zip]` (>= 0.39, 0.105, 9.0.5)
- `test_quick_xml_stays_pinned_exactly` (passes today; guards the `=` pin)

**zip version:** 9.0.5. Read from `~/.cargo/advisory-db/crates/zip`: RUSTSEC-2026-0367/0368/0369/0429/0545/0546/0547 patched `>= 9.0.0`; RUSTSEC-2026-0548 patched `>= 9.0.5`. The threat model's "zip 9" is too loose.

Note: zip 6.0.0 (libduckdb-sys, build-time) stays ignored-by-reason; the audit.toml test still expects those IDs gone, so the code worker must check whether cargo audit still flags 6.0.0 and, if so, the ignore test needs a ruling (L64 says it follows duckdb-rs).

**Failure output** (`uv run pytest tests/test_ci_supply_chain.py -q`): 4 failed, 44 passed.
- audit.toml still lists the IDs
- calamine: `=0.36.1` below (0, 39)
- rust_xlsxwriter 0.99.1 below (0, 105)
- zip =8.6.0 below (9, 0, 5)
