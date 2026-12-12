# SPL-23 batch 6b, calamine and zip upgrade: review (security)

Read `docs/loop/briefs/_rules.md` first, including its disk rule. This review is **read-only** except your report and scratch files outside the repo. Before any `rm -rf`, use a literal absolute path, never a variable.

**Scope:** the uncommitted diff. Context:
- SEC-3 and SEC-10 in `docs/security/threat-model.md`;
- ledger rows L42 to L44, L48, L54, L55 and L64 to L70;
- the reports `docs/loop/reports/spl23-b6b-tests.md` and `spl23-b6b-code.md`.
- For the attack history, read `docs/loop/reports/spl23-b2-recheck*.md` and `spl23-b2b-recheck*.md`.

You are the adversary for the parser upgrade. Run your probes against debug `quark-dev-server`, with a 2.5 GiB footprint watchdog (`footprint -p`, as in the b2b reports) and `/usr/bin/time -l`.
1. **The three new calamine parse paths:**
   - the workbook part named by `_rels/.rels`: relocation, `../` escapes, absolute targets, a missing or duplicated `.rels`, and a target that points into the exempt `xl/worksheets/`;
   - `theme1.xml`: size, nesting and entity amplification;
   - a full Style per `<xf>`: craft the worst `styles.xml` for footprint (many `xf` entries × long font names and `numFmt` codes) and measure it.
   Each must be bounded before calamine opens the file, or held under the watchdog.
2. **Diff calamine 0.36.1 against 0.39.0 yourself.** The sources are in `~/.cargo/registry/src`. Look for any other new allocation or parse path that's reachable from `Xlsx::new` or `worksheet_range`. The code worker found three; look for a fourth.
3. **Regressions:**
   - rerun the batch 2 and 2b attack set quickly: relocation, split events, desync, OLE, `uniqueCount`, width, the cell-text budget, many sheets;
   - check the exports still open.
4. **The audit side:** `cargo audit --deny warnings` passes, and every `build-only: libduckdb-sys` ignore really is build-only. Check with `cargo tree -e normal -i zip@6.0.0`.

**Gate:** `docs/loop/gate.sh quick` with the workbook filters. The code worker passed the full gate, so don't rerun it.

**Report** `docs/loop/reports/spl23-b6b-review.md`: ranked findings, and a verdict: `ship` or `fix`.
