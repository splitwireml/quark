# SPL-21 recheck round 2

**Verdict: fix.** **SPL21-R3: fixed** for its original NOCASE/VARCHAR
reproduction. The required quick and core gates pass. One new **P2** finding is
conditional on a nondefault engine configuration: JSON output is still compared
with the database's default collation.

Reviewed the full tracked implementation/test diff and all seven untracked
implementation/test files on `rust-desktop/macos-backlog`, over HEAD
`beef9f25bbedd72a74c3681e137c741ee030f9e6`. The four candidate hashes in
`spl21-fix2.md` match exactly. This report is the only authored repository file;
production code and tests were not edited.

## Original finding

| Finding | Status | Independent evidence |
|---|---|---|
| SPL21-R3 | **fixed** | Reran the original compiled-library reproduction below, changing only its exact SQL expectation to include `COLLATE "binary"`. Ordinary text and NOCASE each produce one page across five fresh engines and zero display-slice mismatches at offset 50,000. The candidate's two new collation tests also pass in both gates. |

The fix appends binary terms only after all user sorts
(`relation/builder.rs:170,177-181`). Execution and display SQL use the same order
(`relation/builder.rs:223-230`). The user-sort construction in
`relation/builder/sorts.rs:9-19` is byte-for-byte identical to its pre-change block
in HEAD; validation, direction, column quoting, collation and term precedence
are unchanged.

## New finding

### SPL21-R4 — P2 — JSON ties remain non-total with a nonbinary default collation

**Location:** `crates/quark-core/src/relation/builder/sorts.rs:27-30`.

**Trigger:** an engine initialized with a connection whose
`default_collation` is `nocase`, and a generic SQL result containing distinct
JSON strings that differ only by case. `DESCRIBE` reports `JSON`, so the exact
`VARCHAR` check emits `"label" ASC`. In DuckDB 1.5.4 that JSON comparison uses
the connection's default collation and equates distinct visible JSON values.
Appending the remaining constant output columns does not resolve the tie.

The compiled Rust probe below calls the actual `run_page` API on five fresh
engines, with 500,000 grouped JSON values and a constant price. It fails at the
intended runtime invariant, not during compilation or linking:

```text
JSON/default nocase: 5 distinct pages; full-result slice mismatches [100, 100, 100, 100, 100]
assertion `left == right` failed: a JSON tie-break must distinguish visible values
  left: 5
 right: 1
```

An independent Python DuckDB 1.5.4 control over the same fixture gives:

| Final order | Distinct pages, five fresh connections | Full-result slice mismatches |
|---|---:|---|
| `price DESC, label ASC, price ASC` | 5 | `[100, 100, 100, 100, 100]` |
| `price DESC, label COLLATE "binary" ASC, price ASC` | 1 | `[0, 0, 0, 0, 0]` |

**Scope/severity:** this requires a deliberately configured engine connection.
The normal application open paths do not set `default_collation`, and the SQL
guard accepts SELECT statements rather than SET. I did **not** establish a way
for a normal UI user to enable this setting. JSON passes with the application's
default collation. The demonstrated impact is limited to configured core-library
callers. `Engine::new` accepts the configured connection and its readers retain
the setting (`runtime/engine.rs:71-76`, `runtime/pool.rs:41-45`).

**Fix:** include JSON in the binary comparison for generated tie-breaks, while
keeping user sort terms untouched. `label COLLATE "binary"` works on JSON in
the executed control. Add a JSON/default-collation regression alongside the
ordinary JSON control. Do not apply COLLATE indiscriminately to ENUM or UUID:
DuckDB rejects it on those types. This is a proposed fix only; no implementation
was changed during review.

## Other requested checks

- **ENUM:** the compiled page/display probe returns `b, A, a, B, NULL` for
  `ENUM('b','A','a','B')`, preserving native enum order rather than changing it to
  lexical text order. It receives no binary collation term.
- **UUID:** native UUID ordering and NULL placement pass through the actual page
  API and display SQL. UUID receives no text collation term.
- **JSON:** ordinary JSON orders bytewise under the default configuration.
  Explicit `to_json(v) COLLATE nocase` describes as `VARCHAR` and receives the
  binary tie-break correctly. Casting that expression back to JSON removes its
  explicit collation. The connection-default exception is R4 above.
- **User collated sorts:** a descending NOCASE sort with a secondary numeric sort
  yields `b, B, a, A`, proving the secondary sort still precedes the generated
  binary term. The candidate's one-sort control also yields `B, b, A, a, NULL`.
- **Dedupe:** the same compiled fixture with dedupe keeps `b, a` and uses only
  the original user terms followed by the hidden position; no binary term leaks
  into its survivor selection. The branch at `builder.rs:177` excludes all
  dedupe requests from `tie_breaks`. The existing dedupe/rowid/cache/filtered
  consumers in the full core suite pass.
- **Full diff:** inspected the page/statistics parameter split, canonical
  statistics identity, rowid resolver, filtered-relation consumer, result-cache
  test helper, grouped/joined/position tests and width harness. The pytest
  assertion change is explicitly authorized by L23; the helper extraction is
  authorized by L28. No additional finding was identified. The all-column width
  exception remains limited by L27; it was not reopened.

## Gates and limits

Every Rust command used rustup's toolchain by setting
`export PATH="$HOME/.cargo/bin:$PATH"` first.

| Check | Result |
|---|---|
| Required quick gate, all eleven filters below | **PASS**, exit 0; fmt, workspace/all-target clippy, 11 architecture checks, all eleven matching tests |
| `cargo test -p quark-core --locked` | **PASS**, exit 0; 510 passed, 0 failed, 17 ignored |
| This report's compiled-library probes | **2 PASS / 1 FAIL**, exit 101; original R3 and type/user-sort/dedupe controls pass, conditional JSON/default-NOCASE probe fails; runtime 2.95 s, total 5.28 s |
| Independent JSON binary SQL control | **PASS**, one page order and zero mismatches across five fresh connections |
| `git diff --check` | **PASS**, exit 0 |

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
  cached_sql_sort_reuses_prewarmed_stats \
  collated_sql_sort_agrees_across_fresh_engines_and_display_slice \
  binary_tie_break_preserves_user_collation_and_non_text_types
cargo test -p quark-core --locked

rustdoc --edition 2024 --test docs/loop/reports/spl21-recheck2.md \
  -L dependency=target/debug/deps \
  --extern quark_core=target/debug/deps/libquark_core-2882be5dff478871.rlib \
  --extern duckdb=target/debug/deps/libduckdb-0d5b245602e00a39.rlib \
  --test-args --nocapture
```

The quick and core commands ran sequentially in hc terminal `t1gh`; the probes
ran in `t1gj`. Library filenames are specific to this checkout's build. The
report probes use only in-memory databases and do not independently exercise
Find, a ready result table or an actual export file for collated text/JSON.
The required grouped/joined tests cover those consumers on ordinary text.

This recheck requested quick and core gates. Pytest, release width timings,
the full desktop/frontend gate and live UI checks were not rerun. The fix
worker's pytest and earlier performance claims remain its measurements.

## Reviewed-byte identifiers

SHA-256 of `git diff -- crates/quark-core/src crates/quark-core/tests tests/test_backend.py`:
`25b56221bc428a45b83efc98099d42112804651deed2e059203366afa9c821df`.

| File | SHA-256 |
|---|---|
| `crates/quark-core/src/relation/builder.rs` | `fe0928080aebd4f798b5a3e11d49d332cbd3ed0107d0040727cfdb5745efdfcb` |
| `crates/quark-core/src/relation/builder/sorts.rs` | `0cd3e964b3349ce64bbe36d77958b90190145a7e3601200a8d2d5976f4247429` |
| `crates/quark-core/tests/sort_collations.rs` | `7b477588034442bb7c7f10f2c091f44db05bb6209806b932ba3e38d83feebd2a` |
| `crates/quark-core/tests/sort_sql_relations.rs` | `0700fb9f0544cdeebf74f9f0b0b673697d579a355f82f6907925dee29a0b48f6` |
| `crates/quark-core/tests/sort_stats.rs` | `5917de60016c910b24164ce42e9ef73de64413b614eef2ca58ccc923a61d2538` |
| `crates/quark-core/tests/perf_acceptance/sorted.rs` | `acde716a1ad2e2fdd46eb3849b803a3e3d1b525ddcf1868449d7104cbba7ebbf` |
| `crates/quark-core/tests/sort_positions.rs` | `1475b6817332393be9d2b412bb5eeea59e9f4e0fc1a92fbacc23cc26a089adb6` |
| `crates/quark-core/tests/sort_ties.rs` | `980a942dc059a9a01ce2ec7d666cfd7f1d3a514fc9e5cadbf8aa3cd55d345924` |

## Compiled-library probes

### Original R3 reproduction

This is the recheck-1 reproduction with only its expected SQL spelling updated
for the added binary collation. Both the ordinary-text control and NOCASE case
still require one page across five fresh engines and zero display-slice mismatches.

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
        assert!(display.ends_with("ORDER BY \"price\" DESC, \"label\" COLLATE \"binary\" ASC, \"price\" ASC"));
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

### Non-VARCHAR output, user sort precedence, and dedupe

Each type case runs the actual page API and independently executes display SQL.
The ENUM order deliberately differs from lexical string order.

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
    ("ENUM", "SELECT v::ENUM('b','A','a','B') AS v, 1 AS price FROM (VALUES ('a'),('B'),('A'),('b'),(NULL)) t(v)",
     vec![Some("b"), Some("A"), Some("a"), Some("B"), None]),
    ("UUID", "SELECT v::UUID AS v, 1 AS price FROM (VALUES ('ffffffff-ffff-ffff-ffff-ffffffffffff'),('00000000-0000-0000-0000-000000000001'),(NULL)) t(v)",
     vec![Some("00000000-0000-0000-0000-000000000001"), Some("ffffffff-ffff-ffff-ffff-ffffffffffff"), None]),
    ("JSON", "SELECT to_json(v) AS v, 1 AS price FROM (VALUES ('a'),('B'),('A'),('b'),(NULL)) t(v)",
     vec![Some("\"A\""), Some("\"B\""), Some("\"a\""), Some("\"b\""), None]),
    ("VARCHAR", "SELECT to_json(v) COLLATE nocase AS v, 1 AS price FROM (VALUES ('a'),('B'),('A'),('b'),(NULL)) t(v)",
     vec![Some("\"A\""), Some("\"B\""), Some("\"a\""), Some("\"b\""), None]),
];
for (kind, sql, expected) in cases {
    let conn = Connection::open_in_memory().unwrap();
    let columns = describe(&conn, &format!("({sql})"), &[]).unwrap();
    assert!(columns[0].type_name.starts_with(kind), "{kind}: {columns:?}");
    let engine = Engine::new(EngineKind::Node { node_id: kind.into() }, conn).unwrap();
    let request = QueryRequest {
        sorts: vec![Sort { column: "price".into(), direction: Direction::Desc }],
        ..QueryRequest::default()
    };
    let body = engine.read(None, |conn|
        run_page(&engine, conn, &Target::Sql(sql.into()), &request, Format::Json)
    ).unwrap().unwrap();
    let PageBody::Json(body) = body else { panic!("expected JSON") };
    let actual: Vec<_> = body["rows"].as_array().unwrap().iter()
        .map(|row| row["v"].as_str()).collect();
    assert_eq!(actual, expected, "{kind}: page");
    let display = body["sql"].as_str().unwrap();
    assert_eq!(display.contains("COLLATE \"binary\""), kind == "VARCHAR");
    let shown: Vec<Option<String>> = engine.read(None, |conn| {
        let mut statement = conn.prepare(&format!("SELECT v::VARCHAR FROM ({display})")).unwrap();
        statement.query_map([], |row| row.get(0)).unwrap().map(Result::unwrap).collect()
    }).unwrap();
    assert_eq!(shown.iter().map(|v| v.as_deref()).collect::<Vec<_>>(), expected, "{kind}: display");
    println!("{kind}: {actual:?}; type {}", columns[0].type_name);
}

let conn = Connection::open_in_memory().unwrap();
let source = "(SELECT label COLLATE nocase AS label, grp, secondary FROM (VALUES ('a',1,0),('A',1,1),('b',2,0),('B',2,1)) t(label,grp,secondary))";
let columns = describe(&conn, source, &[]).unwrap();
let sorts = vec![Sort { column: "label".into(), direction: Direction::Desc },
                 Sort { column: "secondary".into(), direction: Direction::Asc }];
for dedupe in [false, true] {
    let request = QueryRequest {
        sorts: sorts.clone(),
        dedupe_columns: if dedupe { vec!["grp".into()] } else { Vec::new() },
        ..QueryRequest::default()
    };
    let built = build_query(source, source, &columns, &request).unwrap();
    assert_eq!(built.ordered, built.display);
    let mut statement = conn.prepare(&built.ordered).unwrap();
    let labels: Vec<String> = statement.query_map([], |row| row.get(0)).unwrap()
        .map(Result::unwrap).collect();
    let expected = if dedupe { vec!["b", "a"] } else { vec!["b", "B", "a", "A"] };
    assert_eq!(labels, expected, "dedupe={dedupe}");
    if dedupe {
        assert!(!built.ordered.contains("COLLATE \"binary\""));
        assert!(built.ordered.ends_with("ORDER BY \"label\" DESC, \"secondary\" ASC, \"__quark_position\" ASC"));
    } else {
        assert!(built.ordered.ends_with("ORDER BY \"label\" DESC, \"secondary\" ASC, \"label\" COLLATE \"binary\" ASC, \"grp\" ASC, \"secondary\" ASC"));
    }
    println!("dedupe={dedupe}: {labels:?}");
}
```

### JSON under a nondefault connection collation

This probe explicitly configures `default_collation=nocase`; the application
normally opens connections with DuckDB's default collation. It is separate from
the original R3 reproduction.

```rust
use std::collections::HashSet;
use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::request::{Direction, QueryRequest, Sort};
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};

let mut pages = HashSet::new();
let mut mismatches = Vec::new();
for _ in 0..5 {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("SET default_collation=nocase").unwrap();
    let engine = Engine::new(EngineKind::Node { node_id: "json-default".into() }, conn).unwrap();
    let target = Target::Sql("SELECT to_json(translate(lpad(to_base(i,2),19,'0'),'01','aA')) AS label,
                             1 AS price FROM range(500000) r(i) GROUP BY i".into());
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
        let mut statement = conn.prepare(&format!("SELECT label::VARCHAR FROM ({display})")).unwrap();
        statement.query_map([], |row| row.get(0)).unwrap().map(Result::unwrap).collect()
    }).unwrap();
    assert_eq!(all.len(), 500000);
    mismatches.push(labels.iter().zip(&all[50000..50100]).filter(|(a,b)| a != b).count());
    pages.insert(labels);
}
println!("JSON/default nocase: {} distinct pages; full-result slice mismatches {mismatches:?}", pages.len());
assert_eq!(pages.len(), 1, "a JSON tie-break must distinguish visible values");
assert!(mismatches.iter().all(|count| *count == 0), "display SQL must agree with the page");
```
