# SPL-22 T3 review: `dynamic_or_filter_threshold = 1000`

Worker `spl22-t3-review`, 2026-12-12. Scope: the uncommitted diff, excluding `docs/loop`. Read-only. Context: plan Case 3 / 3a, ledger L85, L92, L93, and the T3 tests and code reports.

**Verdict: ship.** There is no P0 or P1. Three P2s follow. The first is a measured join regression that the orchestrator should record in the ledger. It doesn't block the commit.

## Findings

### P2-1: selective numeric-key joins with 200 to 1000 build keys are about 1.5x slower

The plan quoted one join, 5.2 to 6.4 ms (1.23x). A selective join that returns wide rows costs more than that. These timings use Python `duckdb` 1.5.4, the same engine as `libduckdb-sys 1.10504.0`, on a 5M-row, 44-column on-disk table, read-only. Each figure is the median of 9 runs:

| Query (5M probe rows) | 50 | 1000 | ratio |
|--|--:|--:|--:|
| `l.*` JOIN 60 sparse ids | 5.9 ms | 6.5 ms | 1.10 |
| `l.*` JOIN 200 sparse ids | 8.0 | 11.9 | 1.49 |
| `l.*` JOIN 500 sparse ids | 15.7 | 24.7 | 1.57 |
| `l.*` JOIN 900–1000 sparse ids | 26.0–26.4 | 40.5–41.5 | 1.56 |
| `count(*)` JOIN 1000 sparse ids | 2.1 | 3.0 | 1.43 |
| JOIN on 60–1000 string keys | 9.0–11.1 | 6.4–9.8 | ≤1.0 |
| All-match JOIN to a 1000-row dim (count / LEFT / sorted page of 1000) | 2.6 / 5.2 / 10.4 | 2.8 / 5.1 / 10.7 | ~1.0 |

- **Failure scenario:** a user joins a large source to a lookup of 51 to 1000 sparse integer ids, for example an id list. The join's first page or count now pushes a large OR/IN filter into the probe scan in place of a min/max range. That costs up to +15 ms per query on 5M rows, and it grows with the row count. Results are unchanged.
- **Why only P2:** the extra cost is small in absolute terms, and it only hits selective numeric joins. String keys and all-match joins are neutral or faster. The plan accepted a join cost in exchange for the 3.15x → 1.32x page win.
- **Action:** record the measured join cost in the ledger next to L85 Q4. If joins matter later, the join engine (`runtime/joins.rs`) could `SET dynamic_or_filter_threshold = 50` before lockdown. Not now.

### P2-2: the NULL width case passes with only a 13% margin

The ratio run gave `101.97 <= 115.34 ms`, which is 1.33x against the 1.5x cap. The code worker's run gave 1.32x. That margin is thinner than the sibling cases, most of which run at 1.3x or below with more headroom. Interleaving and medians make a flake unlikely, but a noisy macOS CI runner could trip it. **Failure scenario:** a CI width step fails intermittently with no code change. **Action:** none now. If it flakes, look at T4 (deferred fractions), which removes most of the remaining wide-page cost. Don't relax the cap.

### P2-3: columnar import connection has no direct threshold assertion (the reported gap)

`runtime/cache/columnar.rs:192` opens with `duckdb_config()` like every other opener. I grepped `Connection::open*`, and all 9 production openers take `duckdb_config()`. The gap doesn't matter, for two reasons:
- That connection only writes the cache. Pages read the cache through node and workspace connections, and both are tested after lockdown.
- `duckdb_config_sets_the_dynamic_or_filter_threshold_to_1000` covers the config every opener shares.

Adding a production seam just for this test isn't worth it.

## Checks

1. **Correctness.**
   - The option only shapes the plan: it sets how many hash-join build keys DuckDB pushes as an OR filter, not which rows match. The ratio cases and parity tests pass unchanged.
   - Every opener uses it: node (flat file and DB), workbook node, workspace, join, workbook import, columnar import, the mount probe and the export writer.
   - `duckdb_settings()` reports the option as **GLOBAL** scope. A `cursor()` clone, the same as `try_clone`, reads 1000. So reader-pool connections inherit it, even though the tests only check `primary()`.
   - It survives `lock_configuration`: the node and workspace tests assert `lock_configuration = true` and a threshold of 1000. The join tests use `open_join`'s locked connection, and the import tests lock the connection themselves.
2. **Regressions.**
   - Joins: see P2-1.
   - Find: a 3-column `contains` UNION ALL with the LATERAL count over 2M rows took 15.15 ms at 50 and 15.34 ms at 1000. That's neutral, and expected, since Find has no hash join over 50 keys.
   - User `IN` filters of 700 literals: 2.41 → 2.16 ms.
   - Exports and pivots have no join over 50 build keys, so I didn't measure them.
3. **Tests.**
   - None is vacuous. Each one failed red at `50` in the tests report, with the exact value shown.
   - The NULL case keeps 51 rows, one over the default of 50. Before the change it measured 3.09x (tests report) and 3.15x (code report). After, it measures 1.32x and 1.33x. So it exercises the setting directly.
   - Raising the Python guard from 6 to 7 is correct and keeps the rename check meaningful.

## Gate

- `docs/loop/gate.sh quick dynamic_or_filter_threshold_to_1000 the_same_at_8_and_52_columns`: **GATE PASSED** (fmt, clippy, architecture, the threshold tests; the width cases skip without the env var).
- `QUARK_PERF_WIDTH=ratio cargo test -p quark-core --locked --test perf_acceptance the_same_at_8_and_52_columns -- --nocapture --test-threads 1`: **7 passed, 0 failed** in 133.7 s. NULL case 101.97 ≤ 115.34 ms; all other ratios held.

I deleted the scratch benchmarks' database. The scripts are left in the session scratchpad.
