# SPL-23 b6b recheck round 2 (worker spl23-b6b-recheck2)

**Verdict: `ship`.** N1b is fixed. With names capped at 1 KiB and depth at 1,000, no variant I tried added more than about 24 MiB over the import it carried. The fix-2 claim that no attribute path grows without bound holds, in the code and in live probes. The fix-2 diff adds nothing new. Both gates pass.

## N1b rerun

| Probe | Upload size | Upload | Confirm | Peak footprint |
|--|--|--|--|--|
| Control: small valid workbook | 1,667 B | 201 | 200 in 0.03 s | 12 MiB |
| **Recheck 1's repro:** 990 nested tags, each named 1 MiB − 64 B, closed, with 255 cells inside that reference one shared string of 1 MiB − 64 B | 2,027,028 B | 201 | **422** in 0.04 s | 14 MiB (3.06 GiB, killed, before) |

## Variants on the rest of the open-tag stack

Every probe below except the last two (one-past-the-cap and many attributes on cells) sits at the maximum depth. That's 995 nested tags plus `worksheet`, `sheetData`, `row` and `c`, which comes to 999. Each also holds the worst import: 255 cells that reference one shared string of 1 MiB − 64 B, which is just under the cell-text budget.

**Baseline:** that import alone, with no nesting, peaks at **1,787 MiB**. So the column to read is the difference from the baseline.

| Probe | Upload size | Upload | Confirm | Peak | vs baseline |
|--|--|--|--|--|--|
| Names of exactly 1,024 B (the cap) × 995 | 7,935 B | 201 | 200 in 2.4 s | 1,786 MiB | ±0 |
| Names of 1,025 B (one past the cap) × 10 | 1,738 B | 201 | **422** in 0.01 s | 8 MiB | — |
| Namespace prefix `x:` plus 1,022 B (1,024 in all) × 995. Each tag also declares `xmlns:x` with a value of about 1 MiB | 1,035,799 B | 201 | 200 in 22 s | 1,789 MiB | +2 |
| Names of 1,024 B × 995, each with one attribute **value** of about 1 MiB | 1,029,454 B | 201 | 200 in 23 s | 1,788 MiB | +1 |
| Names of 1,024 B × 995, each with one attribute **key** of about 1 MiB | 1,028,616 B | 201 | 200 in 23 s | 1,788 MiB | +1 |
| Names of 1,024 B × 995, each with **100,000 attributes** (`k0="" …`, about 0.9 MiB) | 223,172,122 B | 201 | 200 in 83 s | 1,784 MiB | −3 |
| Entity reference in names: `a&amp;` plus 1,018 B × 995 | 8,004 B | 201 | 200 in 2.2 s | 1,811 MiB | +24 |
| 200 `<c>` cells, each with 100,000 attributes. calamine iterates the attributes of `<c>` | 44,859,242 B | 201 | 200 in 30 s | 17 MiB | — |

Nothing reached the 2.5 GiB watchdog. The +24 MiB is within run-to-run noise, since the entity reference isn't decoded (see below).

The 22 to 83 s confirms just come from big sheets inflating. That's the existing CPU class, because sheets have no size cap. Memory stays flat.

**Code, which confirms the fix-2 claim:**

- **What quick-xml keeps.** In 0.42, `emit_start` (`reader/state.rs:337-338`, `352-353`) pushes only `event.name()`, the bytes up to the first whitespace, onto `opened_buffer`. It pushes one `usize` onto `opened_starts`. Attributes are never kept.
- **No namespace stack.** calamine's reader is a plain `quick_xml::Reader` (`calamine-0.39.0/src/xlsx/mod.rs:21,45`), not an `NsReader`. So `xmlns` declarations aren't kept.
- **Entity references** in names are raw bytes. They're never decoded, so their length is the length counted.
- **Duplicate-attribute check.** quick-xml switches to hashing past `SMALL_ATTRIBUTE_COUNT` (`events/attributes.rs:1042`). So a tag with many attributes costs O(n) time and O(n) memory, and that memory goes when the tag ends. The run cap bounds each tag at 1 MiB.

## The fix-2 diff

- **`check.rs` `parse`.** The new `name_len` is measured for `Start`, `Empty` and `End`.
  - The `Empty` arm never fires, because `expand_empty_elements` is on, but it does no harm.
  - Refusing long `End` names fails closed and costs nothing.
  - quick-xml pushes a name onto its stack before `parse` sees the event. So at the moment of refusal, the stack holds at most one 1 MiB name over the bound. That's transient and bounded by the run cap.
- **`tests/versions.rs`.** The new `with_part` helper and the two new tests are sound.
  - `workbook_check_caps_element_names_at_one_kib` pins the exact boundary: 1,024 passes and 1,025 fails. It checks this in a sheet and in a whole part, and through `sheet_names`.
  - Nit, no action: `workbook_check_rejects_nested_tags_with_long_names` costs about 17 s of deflate in debug. It's mostly redundant with the boundary test, but it documents the attack shape.

No new findings.

## Gate

- **`docs/loop/gate.sh quick workbook xlsx`:** GATE PASSED, exit 0.
  - Architecture: 11 passed.
  - `workbook`: 93 passed.
  - `xlsx`: 8 + 1 passed.
  - The 1M-row export timing test is ignored, as before.
- **`cargo test -p quark-core --locked`:** exit 0, with 591 passed, 0 failed and 17 ignored.

## Setup

- **Server:** debug `target/debug/quark-dev-server`, built at 05:41, after the last edit to `check.rs` at 05:39. I used fresh data directories for each run.
- **Requests:** `POST /api/nodes/upload`, then `POST /api/nodes/upload/{id}/confirm` with `{"sheets":["S"]}`.
- **Watchdog:** polled `footprint -p <pid> -f bytes` every 0.2 s and killed the server above 2,684,354,560 bytes. It never fired.
- **Inputs:** generated with Python `zipfile`. I deleted the scratch files afterwards.
