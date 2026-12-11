# SPL-21 recheck round 1

**Verdict: fix.** SPL21-R1 and SPL21-R2 are fixed for their original reproductions.
The required gates pass. One new **P1** finding remains: collated text can still leave
different visible rows tied under the all-column fallback.

Reviewed the full uncommitted diff and all six untracked implementation/test files on
`rust-desktop/macos-backlog`, over HEAD `beef9f25bbedd72a74c3681e137c741ee030f9e6`.
The candidate's tracked diff and untracked file hashes match `spl21-fix1.md` exactly.
This report is the only authored file; production code and tests were not edited.

## Previous findings

| Finding | Status | Independent evidence |
|---|---|---|
| SPL21-R1 | **fixed** | The unordered-numbering fallback is removed for plain generic SQL sorts, as L27 requires. The original compiled Rust GROUP BY reproduction now returns one page order across five fresh engines. The new grouped and one-to-many tests also pass their direct-page, ready-result-table, Find and actual CSV-export assertions. The remaining collation edge is recorded separately as R3 below. |
| SPL21-R2 | **fixed** | The original compiled Rust reproduction now observes `[1, 1, 1, 1]` count queries for Dataset unsorted/sorted and SQL unsorted/sorted. Both cache-view regressions pass, including bound filters, unchanged count/column metadata and 50% null fractions. |

The statistics identity now uses the original unnumbered target and its SQL lead parameters
(`relation/builder.rs:233-236`, `relation/target.rs:94-110`, `features/pages/service.rs:70-81,128`).
Physical-cache page execution and result builds use their own parameters; saved results use
none. The analysis path removes the SQL lead only when dedupe actually uses a cached projection
(`relation/filtered.rs:41-46`). I found no additional parameter or cache-identity regression.

## New finding

### SPL21-R3 — P1 — Inherited collations make the all-column tie-break non-total

**Location:** `crates/quark-core/src/relation/builder.rs:180-183`.

The generated `"column" ASC` terms inherit the output column's collation. For a SQL View
containing `label COLLATE nocase`, distinct visible strings such as `A` and `a` compare equal.
Appending every output column therefore does not guarantee that only identical visible rows
remain tied. If other columns also tie, direct pages and independent executions of display SQL
still choose different row orders.

**Reproduction:** The compiled-library doctest below groups 500,000 rows and outputs a constant
price plus a unique 19-character label made of `a`/`A`. Every label has the same NOCASE key.
It sorts price descending, reads 100 rows at offset 50,000 through `run_page`, and compares the
page with the same slice of the complete display-SQL result. Each iteration uses a fresh engine.

```text
collated=false: 1 distinct pages; full-result slice mismatches [0, 0, 0, 0, 0]
collated=true: 5 distinct pages; full-result slice mismatches [100, 100, 100, 100, 100]
```

The collated assertion fails at runtime, with no compilation or linking error. The ordinary
binary-text control passes. A separate in-memory Python DuckDB 1.5.4 probe gives the same
failure. This is a remaining correctness gap in the new fallback, not an objection to L27's
accepted width exception.

**Fix:** Preserve the user's sort terms and add an exact binary/bytewise final tie-break for
text columns whose collation can equate different strings, in both execution and display SQL.
For this fixture, appending either `label COLLATE "binary" ASC` or `encode(label) ASC` to the
existing generated order produces one page across five SQL runs and zero full-result slice
mismatches. Those are independently checked SQL controls, not an implemented fix. Add a
collated-text regression covering direct pages, the result table, Find and export.

The new reproduction reads the full display-SQL result in memory; it does not write an actual
export file or independently exercise Find for the collation case. The ordinary grouped/joined
regressions do exercise both through the required gates.

## Other requested checks

- **Orderable types:** Actual `run_page` calls accept STRUCT, LIST, MAP, BLOB and UNION output
  columns in the generated tie-break, including NULL values. The compiled probe below passes;
  independent SQL reads also show the expected ordering of their non-null values. No unsupported
  ordering was found for these types in DuckDB 1.5.4. This is not a claim about every extension type.
- **NULL ordering and repeated sorts:** Both `NULLS_LAST` and `NULLS_FIRST` settings produce the
  independently specified expected row order. An explicit descending sort followed by another
  ascending sort on that column, plus the generated ascending term, remains valid and preserves
  the first sort's precedence.
- **Names:** Embedded quotes are escaped, duplicate SQL output names are normalized by DuckDB,
  and an invalid sort column is rejected. The existing rowid/hidden-position collision and
  deletion-gap tests also pass.
- **Extraction:** `relation/builder/sorts.rs:9-19` preserves the original sort-term block exactly
  (verified by comparing the source string with HEAD). Validation, error text, ordering,
  direction and quoting are unchanged. The helper is private to its parent via `pub(super)`,
  and all architecture checks pass. The dedupe validation rewrite is logically equivalent.
- **Full diff:** The statistics/page parameter split, result-cache test-key helper, filtered
  relation consumer, width harness and approved pytest assertion change were inspected.
  No additional finding or weakened existing assertion was found. The existing dedupe path
  keeps its prior numbering/QUALIFY behavior; the core suite's dedupe checks pass.

## Independent gates

Every Rust command used `export PATH="$HOME/.cargo/bin:$PATH"` first.

| Check | Result |
|---|---|
| Required quick gate, all nine filters below | **PASS**, exit 0; fmt, workspace/all-target clippy, 11 architecture checks, nine matching tests |
| `cargo test -p quark-core --locked` | **PASS**, exit 0; 508 passed, 0 failed, 17 ignored |
| Original review's two Rust doctests | **PASS**, 2 passed, 0 failed; runtime 0.28 s, total 2.28 s |
| This report's compiled-library edge doctests | **FAIL** as expected for R3: 1 passed, 1 failed; runtime 2.49 s, total 5.44 s |
| `git diff --check` | **PASS** |

```sh
export PATH="$HOME/.cargo/bin:$PATH"
docs/loop/gate.sh quick \
  sorted_view_with_ties_returns_the_same_page_on_every_run \
  sorted_query_with_ties_pages_through_every_row_once \
  sorted_view_with_ties_pages_through_every_row_once \
  page_find_and_export_agree_on_a_sorted_view_with_ties \
  display_sql_of_a_sorted_view_is_a_stable_order \
  grouped_sql_sort_agrees_across_pages_find_and_export \
  one_to_many_sql_sort_agrees_across_pages_find_and_export \
  cached_dataset_sort_reuses_prewarmed_stats \
  cached_sql_sort_reuses_prewarmed_stats
cargo test -p quark-core --locked

rustdoc --edition 2024 --test docs/loop/reports/spl21-review.md \
  -L dependency=target/debug/deps \
  --extern quark_core=target/debug/deps/libquark_core-2882be5dff478871.rlib \
  --extern duckdb=target/debug/deps/libduckdb-0d5b245602e00a39.rlib \
  --test-args --nocapture

rustdoc --edition 2024 --test docs/loop/reports/spl21-recheck1.md \
  -L dependency=target/debug/deps \
  --extern quark_core=target/debug/deps/libquark_core-2882be5dff478871.rlib \
  --extern duckdb=target/debug/deps/libduckdb-0d5b245602e00a39.rlib \
  --test-args --nocapture
```

The first three commands ran sequentially in hc terminal `t1g9`, exit 0. The edge probes
ran in `t1gb`, exit 101. Rust library filenames are specific to this checkout's build.
The recheck brief requests quick and core gates; release performance, pytest and the full
desktop/frontend gate were not rerun. The fix worker's reported width results remain its
measurements. No live source-replacement or workbook timing was performed.

## Reviewed-byte identifiers

SHA-256 of `git diff -- crates/quark-core/src crates/quark-core/tests tests/test_backend.py`:
`8f845120def6e3b2ce31d5db8458757131f4644c0352b9e6d8b371c5ee173582`.

| Untracked implementation/test file | SHA-256 |
|---|---|
| `crates/quark-core/src/relation/builder/sorts.rs` | `12c63df76df3c63ea0973ca1fa33940998245368f3d345dec1b89dfac873a381` |
| `crates/quark-core/tests/sort_sql_relations.rs` | `19ac3be7fabf5849ff5820f5438e341a29a0634539862320b8c011ce5b1d6207` |
| `crates/quark-core/tests/sort_stats.rs` | `5917de60016c910b24164ce42e9ef73de64413b614eef2ca58ccc923a61d2538` |
| `crates/quark-core/tests/perf_acceptance/sorted.rs` | `acde716a1ad2e2fdd46eb3849b803a3e3d1b525ddcf1868449d7104cbba7ebbf` |
| `crates/quark-core/tests/sort_positions.rs` | `1475b6817332393be9d2b412bb5eeea59e9f4e0fc1a92fbacc23cc26a089adb6` |
| `crates/quark-core/tests/sort_ties.rs` | `980a942dc059a9a01ce2ec7d666cfd7f1d3a514fc9e5cadbf8aa3cd55d345924` |

## Compiled-library edge probes

### Collated text must still have one visible row order

This asserts the intended invariant. The binary-text control must pass before the
collated case is evaluated. Each page comes from a fresh in-memory engine; the
full-result comparison consumes display SQL in memory and writes no export file.

```rust
use std::collections::HashSet;
use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::request::{Direction, QueryRequest, Sort};
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};

for collated in [false, true] {
    let mut pages = HashSet::new();
    let mut mismatches = Vec::new();
    for _ in 0..5 {
        let conn = Connection::open_in_memory().unwrap();
        let engine = Engine::new(EngineKind::Node { node_id: "recheck".into() }, conn).unwrap();
        let collation = if collated { "COLLATE nocase" } else { "" };
        let target = Target::Sql(format!(
            "SELECT translate(lpad(to_base(i,2),19,'0'),'01','aA') {collation} AS label,
             1 AS price FROM range(500000) r(i) GROUP BY i"
        ));
        let request = QueryRequest {
            page: 501, page_size: 100,
            sorts: vec![Sort { column: "price".into(), direction: Direction::Desc }],
            ..QueryRequest::default()
        };
        let body = engine.read(None, |conn|
            run_page(&engine, conn, &target, &request, Format::Json)
        ).unwrap().unwrap();
        let PageBody::Json(body) = body else { panic!("expected JSON") };
        let labels: Vec<String> = body["rows"].as_array().unwrap().iter()
            .map(|row| row["label"].as_str().unwrap().to_owned()).collect();
        let display = body["sql"].as_str().unwrap();
        assert!(display.ends_with("ORDER BY \"price\" DESC, \"label\" ASC, \"price\" ASC"));
        let all: Vec<String> = engine.read(None, |conn| {
            let mut statement = conn.prepare(display).unwrap();
            statement.query_map([], |row| row.get(0)).unwrap()
                .map(Result::unwrap).collect()
        }).unwrap();
        assert_eq!(all.len(), 500000);
        mismatches.push(labels.iter().zip(&all[50000..50100]).filter(|(a,b)| a != b).count());
        pages.insert(labels);
    }
    println!("collated={collated}: {} distinct pages; full-result slice mismatches {mismatches:?}", pages.len());
    assert_eq!(pages.len(), 1, "the same sorted View must have one visible page order");
    assert!(mismatches.iter().all(|count| *count == 0), "display SQL must agree with the page");
}
```

### Nested/blob types, NULL ordering, duplicate sort terms and quoted names

```rust
use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::builder::build_query;
use quark_core::relation::describe::describe;
use quark_core::relation::request::{Direction, QueryRequest, Sort};
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};

let cases = [
    ("struct", "SELECT * FROM (VALUES (1, {'a':2,'b':'x'}),(1,{'a':1,'b':'z'}),(1,NULL)) t(price,v)"),
    ("list", "SELECT * FROM (VALUES (1,[2,NULL]),(1,[1,3]),(1,NULL)) t(price,v)"),
    ("map", "SELECT * FROM (VALUES (1,MAP(['a'],[2])),(1,MAP(['a'],[1])),(1,NULL)) t(price,v)"),
    ("blob", "SELECT * FROM (VALUES (1,from_hex('00ff')),(1,from_hex('00aa')),(1,NULL)) t(price,v)"),
    ("union", "SELECT * FROM (VALUES (1,union_value(a:=1)::UNION(a INTEGER,b VARCHAR)),(1,union_value(b:='x')::UNION(a INTEGER,b VARCHAR)),(1,NULL)) t(price,v)"),
];
for (name, sql) in cases {
    let conn = Connection::open_in_memory().unwrap();
    let engine = Engine::new(EngineKind::Node { node_id: "types".into() }, conn).unwrap();
    let request = QueryRequest {
        sorts: vec![Sort { column: "price".into(), direction: Direction::Desc }],
        ..QueryRequest::default()
    };
    let body = engine.read(None, |conn|
        run_page(&engine, conn, &Target::Sql(sql.into()), &request, Format::Json)
    ).unwrap().unwrap();
    let PageBody::Json(body) = body else { panic!("expected JSON") };
    assert_eq!(body["rows"].as_array().unwrap().len(), 3, "{name}");
    assert_eq!(body["rows"][2]["v"].to_string(), "null", "{name}: NULLS LAST");
    println!("{name}: {}", body["rows"]);
}

let sql = "SELECT * FROM (VALUES (NULL,2),(1,3),(1,1),(NULL,1),(2,1)) t(price,v)";
for (setting, expected) in [
    ("NULLS_LAST", vec![(Some(2),1),(Some(1),1),(Some(1),3),(None,1),(None,2)]),
    ("NULLS_FIRST", vec![(None,1),(None,2),(Some(2),1),(Some(1),1),(Some(1),3)]),
] {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&format!("SET default_null_order='{setting}'")).unwrap();
    let columns = describe(&conn, &format!("({sql})"), &[]).unwrap();
    let request = QueryRequest {
        sorts: vec![Sort { column: "price".into(), direction: Direction::Desc },
                    Sort { column: "price".into(), direction: Direction::Asc }],
        ..QueryRequest::default()
    };
    let built = build_query(&format!("({sql})"), &format!("({sql})"), &columns, &request).unwrap();
    let mut statement = conn.prepare(&built.ordered).unwrap();
    let actual: Vec<(Option<i32>,i32)> = statement.query_map([], |row| Ok((row.get(0)?,row.get(1)?)))
        .unwrap().map(Result::unwrap).collect();
    assert_eq!(actual, expected, "{setting}");
    assert_eq!(built.ordered, built.display);
    println!("{setting}: {actual:?}");
}

let conn = Connection::open_in_memory().unwrap();
let sql = r#"SELECT 1 AS "odd""name", 2 AS a, 3 AS a"#;
let columns = describe(&conn, &format!("({sql})"), &[]).unwrap();
let request = QueryRequest {
    sorts: vec![Sort { column: "odd\"name".into(), direction: Direction::Desc }],
    ..QueryRequest::default()
};
let built = build_query(&format!("({sql})"), &format!("({sql})"), &columns, &request).unwrap();
assert!(built.ordered.ends_with(r#"ORDER BY "odd""name" DESC, "odd""name" ASC, "a" ASC, "a_1" ASC"#));
conn.prepare(&built.ordered).unwrap();
let invalid = QueryRequest { sorts: vec![Sort { column: "missing".into(), direction: Direction::Asc }], ..request };
assert!(build_query(&format!("({sql})"), &format!("({sql})"), &columns, &invalid).is_err());
```
