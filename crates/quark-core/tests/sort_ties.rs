//! A View sorted by a column with ties pages, finds and exports in one stable order (SPL-21).
// Each case sorts by `price`, which repeats across many rows, and runs on DuckDB's default thread
// count, so a sort without a tie-break returns tied rows in a different order on each run.
// clippy.toml allows unwrap only inside `#[test]` fns; the helpers below are test code too.
#![allow(clippy::unwrap_used)]

use std::collections::HashSet;
use std::sync::Arc;

use duckdb::Connection;
use quark_core::features::exports::model::{ExportFormat, ExportSheet, JsonLayout};
use quark_core::features::exports::service::{prepare_sheet, write_export};
use quark_core::features::find::model::{CellSearch, SearchDirection};
use quark_core::features::find::service::find_cell;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::run_page;
use quark_core::relation::builder::build_query;
use quark_core::relation::request::QueryRequest;
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};
use quark_core::shared::columns::ColumnMeta;
use serde_json::json;

const RUNS: usize = 5;
/// The View the UI pages: `POST /sql` with the View's plain scan and the sort as a control.
const VIEW: &str = "SELECT * FROM t";

/// `rows` rows of a unique `id`, a `price` with `prices` values and a `tag` only its row contains.
fn engine(rows: u64, prices: u64) -> Engine {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&format!(
        "CREATE TABLE t AS SELECT i AS id, (hash(i) % {prices})::INTEGER AS price,
            'r' || i::VARCHAR || 'x' AS tag FROM range({rows}) r(i)"
    ))
    .unwrap();
    let kind = EngineKind::Node {
        node_id: "ties".to_owned(),
    };
    Engine::new(kind, conn).unwrap()
}

/// Page `page` of `page_size` rows sorted by price, highest first.
fn by_price(page: i64, page_size: i64) -> QueryRequest {
    serde_json::from_value(json!({
        "page": page,
        "page_size": page_size,
        "sorts": [{"column": "price", "direction": "desc"}],
    }))
    .unwrap()
}

/// Runs one page as the `/sql` route does and returns its `id`s and the View SQL it reports.
fn page(engine: &Engine, request: &QueryRequest) -> (Vec<i64>, String) {
    let body = engine
        .read(None, |conn| {
            run_page(
                engine,
                conn,
                &Target::Sql(VIEW.to_owned()),
                request,
                Format::Json,
            )
        })
        .unwrap()
        .unwrap();
    let PageBody::Json(body) = body else {
        panic!("expected a JSON page");
    };
    let ids = body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_i64().unwrap())
        .collect();
    (ids, body["sql"].as_str().unwrap().to_owned())
}

/// The `id`s of one page read with the SQL a page runs without a result table: the builder's
/// ordered query, limited and offset.
fn sql_page(conn: &Connection, ordered: &str, page_size: i64, offset: i64) -> Vec<i64> {
    let sql = format!("SELECT id FROM ({ordered}) AS result LIMIT ? OFFSET ?");
    let mut statement = conn.prepare(&sql).unwrap();
    statement
        .query_map([page_size, offset], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// The row positions that appear more than once, and the count of rows no page returned.
fn repeats_and_gaps(ids: &[i64], rows: u64) -> (usize, usize) {
    let unique: HashSet<i64> = ids.iter().copied().collect();
    let repeats = ids.len() - unique.len();
    let gaps = usize::try_from(rows).unwrap() - unique.len();
    (repeats, gaps)
}

#[test]
fn sorted_view_with_ties_returns_the_same_page_on_every_run() {
    // The reported case: 2M rows, 1,000 prices, the page at offset 500,000. Each run is a fresh
    // engine, as after a restart, so no response or result table can answer it.
    let pages: Vec<Vec<i64>> = (0..RUNS)
        .map(|_| page(&engine(2_000_000, 1_000), &by_price(5_001, 100)).0)
        .collect();
    let distinct: HashSet<&Vec<i64>> = pages.iter().collect();
    assert_eq!(
        distinct.len(),
        1,
        "{} different pages at offset 500,000 in {RUNS} runs",
        distinct.len()
    );
}

#[test]
fn sorted_query_with_ties_pages_through_every_row_once() {
    // Pages laid end to end, each its own query as the UI sends them, must hold every row once.
    // 300,000 rows with 100 prices; 30 pages of 10,000 rows keep the case to a few seconds.
    const ROWS: u64 = 300_000;
    const SIZE: i64 = 10_000;
    let engine = engine(ROWS, 100);
    let columns = ["id", "price", "tag"].map(|name| ColumnMeta {
        name: name.to_owned(),
        type_name: if name == "tag" { "VARCHAR" } else { "BIGINT" }.to_owned(),
    });
    let built = build_query("t", "t", &columns, &by_price(1, 100)).unwrap();
    let pages = i64::try_from(ROWS).unwrap() / SIZE;
    let ids: Vec<i64> = engine
        .read(None, |conn| {
            (0..pages)
                .flat_map(|page| sql_page(conn, &built.ordered, SIZE, page * SIZE))
                .collect()
        })
        .unwrap();
    let (repeats, gaps) = repeats_and_gaps(&ids, ROWS);
    assert_eq!(
        (repeats, gaps),
        (0, 0),
        "pages repeated {repeats} rows and skipped {gaps}"
    );
}

#[test]
fn sorted_view_with_ties_pages_through_every_row_once() {
    // The same through `run_page`, 1,000-row pages over 300,000 rows: the first pages run the
    // ordered query and the later ones read the result table the second request starts building.
    const ROWS: u64 = 300_000;
    const SIZE: i64 = 1_000;
    let engine = engine(ROWS, 100);
    let pages = i64::try_from(ROWS).unwrap() / SIZE;
    let ids: Vec<i64> = (1..=pages)
        .flat_map(|number| page(&engine, &by_price(number, SIZE)).0)
        .collect();
    let (repeats, gaps) = repeats_and_gaps(&ids, ROWS);
    assert_eq!(
        (repeats, gaps),
        (0, 0),
        "pages repeated {repeats} rows and skipped {gaps}"
    );
}

/// The row Find selects for `term` in the `tag` column of the View `sql`, from the top.
fn found_row(engine: &Engine, sql: &str, term: &str) -> i64 {
    let request = CellSearch {
        sql: sql.to_owned(),
        term: term.to_owned(),
        columns: vec!["tag".to_owned()],
        after_row: -1,
        after_column: -1,
        direction: SearchDirection::Next,
    };
    let response = engine
        .read(None, |conn| find_cell(engine, conn, &request))
        .unwrap()
        .unwrap();
    response.found.unwrap().row
}

/// The `id`s of a CSV export of the View `sql`, in file order.
fn exported_ids(engine: Engine, sql: &str) -> Vec<i64> {
    let dir = tempfile::tempdir().unwrap();
    let sheet = ExportSheet {
        node_id: "ties".to_owned(),
        name: "Sorted".to_owned(),
        sql: sql.to_owned(),
    };
    let prepared = engine
        .read(None, |conn| prepare_sheet(conn, &sheet))
        .unwrap()
        .unwrap();
    let engine = Arc::new(engine);
    let file = write_export(
        ExportFormat::Csv,
        JsonLayout::default(),
        &[(engine, prepared)],
        dir.path(),
    )
    .unwrap();
    std::fs::read_to_string(file.path())
        .unwrap()
        .lines()
        .skip(1)
        .map(|line| line.split(',').next().unwrap().parse().unwrap())
        .collect()
}

#[test]
fn page_find_and_export_agree_on_a_sorted_view_with_ties() {
    // The UI's Find and export both read the SQL the page reports (`result.sql` in App.svelte).
    const PAGE: i64 = 501;
    const SIZE: i64 = 100;
    let engine = engine(1_000_000, 1_000);
    let (ids, sql) = page(&engine, &by_price(PAGE, SIZE));
    let offset = (PAGE - 1) * SIZE;

    // Find must select each sampled page row where the page shows it.
    let shown: Vec<(i64, i64)> = [0, 37, 99]
        .map(|index| (offset + index, ids[usize::try_from(index).unwrap()]))
        .to_vec();
    let found: Vec<(i64, i64)> = shown
        .iter()
        .map(|&(_, id)| (found_row(&engine, &sql, &format!("r{id}x")), id))
        .collect();
    // The export must hold the page's rows at the page's place, in the page's order.
    let exported = exported_ids(engine, &sql);
    let start = usize::try_from(offset).unwrap();
    let slice = exported[start..start + ids.len()].to_vec();
    let mismatched = ids.iter().zip(&slice).filter(|(a, b)| a != b).count();
    assert_eq!(
        (found, mismatched),
        (shown, 0),
        "Find's (row, id) against the page's, and export rows out of the page's order"
    );
}

#[test]
fn display_sql_of_a_sorted_view_is_a_stable_order() {
    // Find and export rerun the display SQL; two runs of it must agree with each other too.
    let engine = engine(2_000_000, 1_000);
    let (_, sql) = page(&engine, &by_price(1, 100));
    let runs: HashSet<Vec<i64>> = (0..RUNS)
        .map(|_| {
            engine
                .read(None, |conn| sql_page(conn, &sql, 100, 500_000))
                .unwrap()
        })
        .collect();
    assert_eq!(runs.len(), 1, "{} orders in {RUNS} runs", runs.len());
}
