# SPL-23 b2 fix 5

- **P1-d:** `check` reads the first 8 bytes, then rewinds. On the OLE signature `D0CF11E0A1B11AE1` it returns the new `WorkbookUnsupported` ("Password-protected or legacy (.xls) workbooks aren't supported"). `open_failed` in `state.rs` maps it to 422. This runs before any zip or calamine work. It is a sibling of `WorkbookTooLarge`, so the "too large" message stays accurate.
- **Test:** `workbook_check_rejects_an_ole_signature_before_any_zip_work` in `tests/versions.rs` calls `check_workbook` alone, so calamine is never called and it can't hang. It moved there because `budget.rs` hit the 400-line cap.
- **P2-c:** the differential test now runs 1,536 cases. It takes 9.5 s in debug.
- **Gate:** `gate.sh quick workbook_check oversized_workbook` passed. `cargo test -p quark-core --locked` ran 540 passed, 0 failed.
