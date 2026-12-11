# SPL-23 batch 5 recheck, round 1

**Verdict: ship.** P2-1, P2-2 and P2-4 are fixed. The P2-3 note is accurate, with two small gaps (N2). Nothing new at P0 or P1.

## Gate
- Quick gate with the filters from the tests report plus the new `error_class_finds_the_duckdb_error_type_in_wrapped_details`: **GATE PASSED**. fmt and clippy were clean, and all 6 named tests ran and passed.
- `uv run pytest tests/test_dev_servers.py`: 3 passed.
- `cargo test -p quark-core --locked`: 533 lib tests plus every integration binary passed, with no failures.

## P2-1: fixed (live probes)
I ran a debug `quark-dev-server` on port 0 with a scratch data dir and uploaded `people_secret.csv`. Its `ssn` column holds `123-45-6789` and `Payroll Error`.

| Probe | Detail prefix in the response (full detail kept) | Logged class |
|--|--|--|
| SQL `CAST(ssn AS INTEGER)` | `Invalid SQL query: Conversion Error: … '123-45-6789' …` | `Conversion Error` |
| SQL with `'ZZTOPSECRET'` and a bad column | `Invalid SQL query: Binder Error: …` | `Binder Error` |
| SQL `SELEC ZZTOPSECRET FROM` | `Invalid SQL query: Parser Error: …` | `Parser Error` |
| SQL on a missing table `secret_tbl_zz` | `Invalid SQL query: Catalog Error: …` | `Catalog Error` |
| SQL cast where the value is `'Payroll Error'` | `Invalid SQL query: Conversion Error: … 'Payroll Error' …` | `Conversion Error` |
| Formula `max('FORMULASECRET'::INT)` | `This metric formula did not run: Conversion Error: …` | `Conversion Error` |
| Formula `sum(CAST(ssn AS INT))`, on both the dataset and `sql/visualize` | `This metric formula did not run: Conversion Error: …` | `Conversion Error` |
| Formula `max('a:Salary Error:b'::INT)` | `… Conversion Error: … 'a:Salary Error:b' …` | `Conversion Error` |
| Filter `amt >= 'FILTERSECRET'` | `Invalid filter value: Conversion Error: …` | `Conversion Error` |
| Filter `amt = 'x:Salary Error:y'` | `Invalid filter value: Conversion Error: …` | `Conversion Error` |
| Spec in the wrong shape (bad JSON) | `Failed to deserialize …` | `other` |

I grepped the whole stderr log for `123-45-6789|ZZTOPSECRET|FORMULASECRET|FILTERSECRET|Salary|Payroll|secret_tbl|people_secret|INT32|INT64|LINE 1|/Users|scratchpad` and got **0 hits**. The text after `Conversion Error` never comes along. A value shaped like a class (`x:Salary Error:y`) also loses, because DuckDB's own class comes earlier in the detail. The test now uses the real prefixed shape.

## P2-2: fixed
`dev:tunnel` is gone. `frontend/package.json` has no diff against HEAD, and only `"dev": "vite"` is left. `vite.config.ts` has no `host` and no `allowedHosts`.

## P2-4: fixed
`test_vite_server_has_no_host_key` uses the regex `\bhost\s*:`. It catches `host: true` and `host: '::'`. It doesn't false-match `allowedHosts:` or a `localhost:` URL, because there's no word boundary before `host` in either.

## P2-3: the note is accurate
The SEC-7 residual in `threat-model.md` names the io-error home paths and the dataset IDs in the request path, which decode to file and table names. The live log confirms both: the path carried `WyJtYWluIiwicGVvcGxlX3NlY3JldCJd`. See N2.

## New findings (diff since the review)
Only `http/mod.rs` (`error_class`), `http/tests.rs`, `threat-model.md` and `tests/test_dev_servers.py` changed, plus the `package.json` revert. `dev_app` is unchanged.

### N1 (nit). `error_class` looks for ` Error` in every segment, not just the second
The review's fix asked for the second segment only. The fix scans all segments for the first plain-word `<…> Error`. Suppose a detail has no DuckDB class but carries a user value with a colon-delimited, letters-only segment ending in ` Error`. One example would be `Could not open source: <error>` at `state.rs:24`, if the inner error were not DuckDB-shaped. That segment would then be logged.

- **Bound:** 40 or fewer ASCII letters and spaces, ending in ` Error`. No digits, quotes, slashes or dots get through.
- **Failure scenario:** none that I could reach live. Every real SQL, formula and filter detail puts DuckDB's class first. A Finder file name with `:` shows up as `/` on disk, and a path segment holds slashes.

No action needed.

### N2 (nit). The P2-3 note leaves out a few sites, and says an issue already exists
- The review also listed `%error` on io and DuckDB errors in exports, `uploads.rs:105` and `catalog.rs:102`. The note lists only `files.rs`, `dirs.rs`, `state.rs` and `downloads.rs`.
- "a follow-up issue tracks it (L63)" reads as if the issue exists. L63 only records the residual.

The orchestrator should file the issue, or the note should say "to be tracked". Either way, the file list should be completed when that issue is written.

## Cleanup
The dev server is stopped, and the scratch data dir, CSV and logs are deleted.
