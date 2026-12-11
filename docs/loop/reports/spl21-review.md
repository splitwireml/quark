# SPL-21 review

**Verdict: fix.** Two findings: one P1 correctness gap and one P2 statistics-cache regression.
The required quick gate and core suite pass. The release width case also passes independently.

Reviewed the uncommitted production/test changes and the new sort/width tests on
`rust-desktop/macos-backlog`, over HEAD `beef9f25bbedd72a74c3681e137c741ee030f9e6`.
No production or test files were edited. The only authored file is this report.

## Ranked findings

### SPL21-R1 — P1 — The fallback numbers an unstable SQL result, so its tie-break is still unstable

**Location:** `crates/quark-core/src/relation/builder.rs:210-226`
(`row_number() OVER ()`, the fallback at line 222, and the display relation at line 226).

**Failure scenario:** A SQL View aggregates or joins rows, or already has an ORDER BY with ties.
For example, create 500,000 rows with unique `id`, 100 repeating `price` values and a unique `tag`,
then open `SELECT id, price, min(tag) AS tag FROM t GROUP BY id, price` and sort by `price DESC`.
The projection classifier rejects GROUP BY and joins, so this uses the new numbered fallback.
An unordered row number is unique only within that execution. DuckDB can emit the grouped/joined
input in a different order on another execution, giving the same record a different tie-break.
Consequently, direct pages, the background result-table build, Find's numbered table, and export
can all freeze different orders for the same unchanged source and controls.

**Independent SQL evidence:** In-memory DuckDB **1.5.4**, default **10 threads**, using the exact
numbered/display SQL shape in the builder: five reads at offset 50,000 produced four different
100-row pages for the grouped View, while the plain-table control produced one. A separate
page/Find/export-shaped run gave:

```text
expected Find (row, id): [(50000, 488549), (50037, 307774), (50099, 149050)]
actual Find   (row, id): [(50249, 488549), (49961, 307774), (50023, 149050)]
export slice: 100 / 100 rows differed from the page
```

The export-shaped probe consumed the complete ordered query in memory and compared its slice;
it did not write an export file. Additional 2M-row probes produced three distinct pages for a
one-to-many join, five for UNION, and five for an inner `ORDER BY price`. The dependencies in
Cargo.lock are duckdb/libduckdb-sys `1.10504.0`; the SQL probe used Python DuckDB `1.5.4`.
The Rust reproduction below exercises `run_page` directly against the compiled implementation:
it failed with **two distinct pages in five fresh engines**, expected one.

**Fix:** Give these targets a stable row identity before serving the first page. Carry deterministic
source provenance through supported joins/grouping, or materialize one numbered result and make
page, Find and export all consume that same generation; do not independently rerun unordered
numbering for each consumer. If stability is required across rebuilds too, the initial order also
needs a deterministic key. Add grouped and one-to-many-join cases to the repeated-page,
page-to-result-cache, Find and export checks. Keep the cheap physical-rowid route for plain scans.

### SPL21-R2 — P2 — Adding a sort discards the already-computed statistics of cached sources

**Location:** `crates/quark-core/src/relation/builder.rs:238-240`, with the new sort-driven resolution
at `crates/quark-core/src/relation/target.rs:68-75,104-112` and the consumer key at
`crates/quark-core/src/features/pages/service.rs:118`.

**Failure scenario:** Load an already-imported CSV/Parquet dataset with no controls, then click a
sort column without changing the filter. The first count/null cache entry is keyed by
`(SELECT * FROM "main"."t")` and `[]`. The sorted request now resolves the cache table and keys
its statistics by `(SELECT * FROM "cache_<hash>".main.data)` and `[]`. These strings differ,
so it runs the full count/null aggregates again. The same change affects cached SQL Views:
the unsorted identity uses `query(?)` plus the source SQL parameter, whereas sorting substitutes
the cache table and clears that parameter. Unchanged data now has two statistics identities.

This is a performance/identity regression, not evidence of wrong returned values. It violates the
retained count/null-cache behavior: skeleton design §6.2 says sorting/paging the same filter set
skips the scans after the first page; parity design §5.3 retains that behavior. The existing
`sort_change_reuses_stats` test compares two already-sorted requests over a physical table, so
it cannot catch the cached-view transition. The width harness deliberately changes the filter
on every request, so it also does not exercise this reuse.

**Fix:** Keep a canonical unnumbered target/filter identity for statistics regardless of whether
the page uses physical rowids. Keep execution SQL and its bound parameters separate where cache
projection substitution changes them. Add a prewarmed cache-view regression for both Dataset
and Sql: unsorted page, then sorted page, with `count_queries` remaining one and identical
count/null metadata. The report's second Rust reproduction covers that transition and failed
with **`[1, 2, 1, 2]`** (Dataset unsorted/sorted, then Sql unsorted/sorted), expected `[1, 1, 1, 1]`.

## Gates and performance

All commands used rustup first: `export PATH="$HOME/.cargo/bin:$PATH"`.

| Check | Independent result |
|---|---|
| Prescribed `docs/loop/gate.sh quick` with all five exact filters from `spl21-code.md` | PASS, exit 0; fmt, workspace/all-target clippy, 11 architecture tests, all five filters |
| `cargo test -p quark-core --locked` | PASS, exit 0; 504 passed, 0 failed, 17 ignored |
| `cargo test -p quark-core --release --test perf_acceptance -- --ignored --nocapture sorted_view_with_ties` | PASS, exit 0; 1 passed, 16 filtered out; 34.84 s test execution |
| `git diff --check` | PASS |
| Two report doctests using the compiled Rust library | Both reproduced the findings: 0 passed, 2 failed, exit 101; assertion failures, no compilation/link errors |
| Shared pytest, Rust and Python | Not rerun by this reviewer; code-worker report records both as passing |

Release medians, milliseconds, independently rerun after the core suite completed:

| Route / offset | Old 8 | Old 52 | Tied 8 | Tied 52 | Factor 8 | Factor 52 | Factor 52 / factor 8 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Dataset / 0 | 14.98 | 159.20 | 11.37 | 106.50 | 0.759 | 0.669 | 0.881 |
| SQL / 0 | 15.13 | 197.25 | 11.92 | 117.34 | 0.788 | 0.595 | 0.755 |
| Dataset / 1,000,000 | 64.17 | 477.61 | 34.51 | 134.59 | 0.538 | 0.282 | 0.524 |
| SQL / 1,000,000 | 66.45 | 488.26 | 34.85 | 128.40 | 0.524 | 0.263 | 0.502 |

The L22 factors are below 1.2, all four dataset overhead factors are below L24's 1.5,
and all eight gated tied times are below L26's 2,000 ms cap. The harness measures uncached
statistics/page execution, with a ready columnar cache: fresh bound filter values prevent
statistics/result reuse, both timing paths include count/null aggregates and Arrow encoding,
and `Table::finish` really asserts the bounds. The original baseline omits some service/HTTP
overhead, which does not inflate its time to make the candidate look faster.

Numbered SQL fallback remains width-sensitive: first page **62.22 / 637.72 ms** (8 / 52 columns),
deep page **183.74 / 1,485.72 ms**. These are reported-only measurements, as the implementation
report and L24 describe; the fallback loop does not add assertions to `gates`. The passing
fixture bounds do not establish a cap for every SQL shape, workbook sheet or live file scan.

## Other reviewed areas

- **Dedupe:** No new behavior difference found. Nonempty dedupe retains the same QUALIFY/order,
  position allocation, cache helper and source-statistics path. Physical tables still use its
  previous fallback. Relevant existing tests passed in the complete core suite.
- **Collisions/deletions:** The hidden name still uses the case-insensitive collision loop;
  real user `rowid` columns disable the physical route. The two new position tests pass,
  including deleted-row gaps, two sort terms and preserved colliding user columns.
- **Result cache:** Producer and consumer both derive the key from the same ordered query and
  parameters. No new wrong-entry collision found. The revised test helper still retains the
  source-mutation/equality and eviction assertions; it no longer independently asserts a
  hard-coded SQL spelling. R1 remains a disagreement between independently executed results,
  even after a result table freezes one of them.
- **Rebuild/re-registration:** Caches remain engine-owned, and `cache_ready` invalidates matching
  engines with source identity checks. Display SQL retains public source names. No new stale
  cache crossing was identified statically. A page and later export spanning a source replacement
  are not pinned to one snapshot by this change; no live replacement race was executed here.
- **Workbooks:** Node sheets are physical tables and can take the new rowid route; ordinary
  project sheet views lack the flat-file cache marker and fall back to numbering. This is not
  covered by the sorted width fixture. No independent workbook/source-rebuild timing was run.
- **Shared tests:** The pytest `endswith` to containment change is exactly L23's approved change;
  the five tester-owned tie tests are intact. No additional weakened assertion was found.

## Reproductions against the compiled Rust library

These blocks are executable Markdown doctests. They assert the intended invariant and are
expected to fail on the reviewed candidate. They create only in-memory DuckDB databases;
the test runner's generated build artifacts are outside source files.

Executed with the already-built libraries from this checkout:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
rustdoc --edition 2024 --test docs/loop/reports/spl21-review.md \
  -L dependency=target/debug/deps \
  --extern quark_core=target/debug/deps/libquark_core-2882be5dff478871.rlib \
  --extern duckdb=target/debug/deps/libduckdb-0d5b245602e00a39.rlib \
  --test-args --nocapture
```

Result: both intended-invariant assertions failed, runtime 0.36 s; all doctests including
compilation took 3.48 s. Library filenames are specific to this build.

### R1: grouped SQL must return the same page on fresh engines

```rust
use std::collections::HashSet;
use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::request::{Direction, QueryRequest, Sort};
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};

let mut pages = HashSet::new();
for _ in 0..5 {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE t AS SELECT i AS id,
        (hash(i)%100)::INTEGER AS price, 'r'||i::VARCHAR||'x' AS tag
        FROM range(500000) r(i)").unwrap();
    let engine = Engine::new(EngineKind::Node { node_id: "review".into() }, conn).unwrap();
    let target = Target::Sql(
        "SELECT id, price, min(tag) AS tag FROM t GROUP BY id, price".into());
    let request = QueryRequest {
        page: 501,
        page_size: 100,
        sorts: vec![Sort { column: "price".into(), direction: Direction::Desc }],
        ..QueryRequest::default()
    };
    let body = engine.read(None, |conn|
        run_page(&engine, conn, &target, &request, Format::Json)
    ).unwrap().unwrap();
    let PageBody::Json(body) = body else { panic!("expected JSON") };
    pages.insert(body["rows"].to_string());
}
println!("grouped SQL distinct pages in five fresh engines: {}", pages.len());
assert_eq!(pages.len(), 1, "the same sorted View must have one page order");
```

### R2: sorting a cached source must reuse its count and null fractions

```rust
use std::sync::atomic::Ordering;
use duckdb::Connection;
use quark_core::features::pages::model::Format;
use quark_core::features::pages::service::run_page;
use quark_core::relation::request::{Direction, QueryRequest, Sort};
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};
use quark_core::shared::ids::dataset_id;

let mut counts = Vec::new();
for sql in [false, true] {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(r#"
        ATTACH ':memory:' AS "cache_0123456789abcdef";
        CREATE TABLE "cache_0123456789abcdef".main.data AS
            SELECT i AS a FROM range(10) r(i);
        CREATE VIEW main.t AS SELECT * FROM "cache_0123456789abcdef".main.data;
        COMMENT ON VIEW main.t IS 'quark:columnar:"cache_0123456789abcdef".main.data';
    "#).unwrap();
    let engine = Engine::new(EngineKind::Node { node_id: "review".into() }, conn).unwrap();
    let target = if sql {
        Target::Sql("SELECT * FROM main.t".into())
    } else {
        Target::Dataset(dataset_id("main", "t"))
    };
    for sorted in [false, true] {
        let request = QueryRequest {
            sorts: if sorted {
                vec![Sort { column: "a".into(), direction: Direction::Desc }]
            } else { vec![] },
            ..QueryRequest::default()
        };
        engine.read(None, |conn|
            run_page(&engine, conn, &target, &request, Format::Json)
        ).unwrap().unwrap();
        counts.push(engine.counters.count_queries.load(Ordering::Relaxed));
    }
}
println!("count queries: dataset [unsorted, sorted], SQL [unsorted, sorted]: {counts:?}");
assert_eq!(counts, vec![1, 1, 1, 1], "sort must not rescan statistics");
```

## Reviewed-byte identifiers

SHA-256 of `git diff -- crates/quark-core/src crates/quark-core/tests tests/test_backend.py`:
`97d8b26a220572f2a9a4c4bef9bd2245aaefd0150676dd76af6051651a1be0e7`.
This digest covers tracked production/test changes; the new test files are identified separately:

| File | SHA-256 |
|---|---|
| `crates/quark-core/tests/perf_acceptance/sorted.rs` | `856d8f1e1b96bd50903aa88ba2c7c42f214b475a80de56a5579c93b87029ca3b` |
| `crates/quark-core/tests/sort_positions.rs` | `1475b6817332393be9d2b412bb5eeea59e9f4e0fc1a92fbacc23cc26a089adb6` |
| `crates/quark-core/tests/sort_ties.rs` | `980a942dc059a9a01ce2ec7d666cfd7f1d3a514fc9e5cadbf8aa3cd55d345924` |
