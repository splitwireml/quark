//! SPL-22 baselines: deduped pages at 8 and 52 columns for cell edits, macro formulas and NULLs.
// Record-only: each step prints the median at 8 and at 52 columns and their ratio; nothing is
// capped. Each source gets three timings: `count` (the deduped row count), `stats` (that count
// plus the null fractions the page measures) and `page` (the whole first page on `/sql`).
// The NULL fixture is the dedupe fixture's columns with about 1 row in 20 NULL in every column
// but `id` and `sku`, registered beside it in the same state.
// Run: `cargo test -p quark-core --test perf_acceptance spl22 -- --ignored --nocapture --test-threads 1`
// clippy.toml allows unwrap only inside `#[test]` fns; the helpers below are test code too.

use super::dedupe::{Source, sources, timed_sql_page};
use super::routes::reads_cache;
use super::*;
use duckdb::types::Value as Cell;
use quark_core::features::sources::service::project_views;
use quark_core::relation::filtered::filtered;
use quark_core::runtime::registry::DEFAULT_PROJECT_ID;
use quark_core::shared::sql::quote_ident;

/// The dedupe fixture's columns as (expression, name), 8 of them or 52 (30 VARCHAR).
fn source_columns(is_wide: bool) -> Vec<(String, String)> {
    let mut columns: Vec<(String, String)> = [
        ("i", "id"),
        ("(hash(i) % 50)::INTEGER", "grp"),
        ("round((hash(i + 1) % 1000000) / 100.0, 2)", "price"),
        ("(hash(i + 2) % 100)::INTEGER", "qty"),
        (
            "DATE '2020-01-01' + (hash(i + 3) % 1500)::INTEGER",
            "ordered",
        ),
        ("'SKU-' || lpad(i::VARCHAR, 9, '0')", "sku"),
        ("'region-' || (hash(i + 4) % 8)::VARCHAR", "region"),
        ("'note ' || md5(i::VARCHAR)", "note"),
    ]
    .map(|(expr, name)| (expr.to_owned(), name.to_owned()))
    .to_vec();
    if is_wide {
        columns.extend((0..17).map(|k| {
            (
                format!("(hash(i + {}) % 100000)::BIGINT", 100 + k),
                format!("n{k}"),
            )
        }));
        columns.extend((0..27).map(|k| {
            let expr = format!("'text {k} ' || (hash(i + {}) % 100000)::VARCHAR", 200 + k);
            (expr, format!("t{k}"))
        }));
    }
    columns
}

/// 2M rows like the dedupe fixture's, with every column but `id` and `sku` NULL in ~1 row in 20.
fn write_null_source(path: &Path, is_wide: bool) {
    let select = source_columns(is_wide)
        .into_iter()
        .enumerate()
        .map(|(k, (expr, name))| match name.as_str() {
            "id" | "sku" => format!("{expr} AS {name}"),
            _ => format!(
                "CASE WHEN hash(i + {}) % 20 = 0 THEN NULL ELSE {expr} END AS {name}",
                5000 + k
            ),
        })
        .collect::<Vec<_>>()
        .join(", ");
    let target = path.to_string_lossy().replace('\'', "''");
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&format!(
        "COPY (SELECT {select} FROM range({ROWS}) t(i)) TO '{target}' (FORMAT parquet)"
    ))
    .unwrap();
}

/// The NULL fixture's 8- and 52-column sources, uploaded into the dedupe fixture's state.
pub(super) fn null_sources() -> &'static [Source; 2] {
    static NULLS: OnceLock<[Source; 2]> = OnceLock::new();
    NULLS.get_or_init(|| {
        let state = &sources().state;
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dedupe-acceptance");
        let nodes =
            [("dedupe-nulls-narrow", false), ("dedupe-nulls-wide", true)].map(|(node, is_wide)| {
                let name = format!("{node}.parquet");
                let file = root.join(&name);
                write_null_source(&file, is_wide);
                register_upload(state, None, node, &name, &file).unwrap();
                node
            });
        let views = project_views(state, DEFAULT_PROJECT_ID).unwrap();
        nodes.map(|node| {
            let info = datasets(state, node).unwrap().remove(0).info;
            let view = views.iter().find(|view| view.source_id == node).unwrap();
            wait_until("the columnar import", || reads_cache(state, node));
            wait_until("the View's columnar import", || {
                reads_cache(state, &view.node_id)
            });
            Source {
                node,
                dataset: info.id,
                table: format!("{}.{}", quote_ident(&info.schema), quote_ident(&info.name)),
                view_node: view.node_id.clone(),
                view_sql: view.sql.clone(),
                columns: view.columns.clone(),
            }
        })
    })
}

/// `buildMutationSql`: the View with `formula AS alias` inserted at `index`.
fn formula(source: &Source, index: usize, formula: &str, alias: &str) -> String {
    let mut select: Vec<String> = source.columns.iter().map(|c| quote_ident(c)).collect();
    select.insert(index, format!("{formula} AS {}", quote_ident(alias)));
    let sql = &source.view_sql;
    format!(
        "SELECT {} FROM (\n{sql}\n) AS mutation_source",
        select.join(", ")
    )
}

/// `buildCellEditSql`: the View with row 5's `note` set to 'edited', the row found by number.
fn cell_edit(source: &Source) -> String {
    let select = source
        .columns
        .iter()
        .map(|column| match column.as_str() {
            "note" => "CASE WHEN \"__quark_row_number\" = 5 THEN cast_to_type('edited', \"note\") \
                       ELSE \"note\" END AS \"note\""
                .to_owned(),
            _ => quote_ident(column),
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "SELECT {select} FROM (\nSELECT *, row_number() OVER () AS \"__quark_row_number\" FROM (\n{}\n) AS cell_edit_source\n) AS cell_edit_numbered",
        source.view_sql
    )
}

/// A first page filtered on `id` above a fresh number, sorted by `sort` descending, deduped on `key`.
fn body(key: Option<&str>, sort: &str) -> Value {
    let fresh = FRESH.fetch_add(1, Ordering::Relaxed);
    json!({
        "page": 1,
        "page_size": 100,
        "filters": [{"column": "id", "operator": ">", "value": fresh}],
        "sorts": [{"column": sort, "direction": "desc"}],
        "dedupe_columns": key.into_iter().collect::<Vec<_>>(),
    })
}

fn cell(value: &Value) -> Cell {
    match value {
        Value::String(text) => Cell::Text(text.clone()),
        other => Cell::BigInt(other.as_i64().unwrap()),
    }
}

/// Times `SELECT <select> FROM <relation>` over the filtered relation, as the page's stats do.
/// `select` gets the relation's columns and whether it is the rowid route; returns (route, time).
fn timed_relation(
    source: &Source,
    sql: &str,
    body: &Value,
    select: &dyn Fn(&[quark_core::shared::columns::ColumnMeta], bool) -> String,
) -> (bool, Duration) {
    let engine = sources().state.engine_for_node(&source.view_node).unwrap();
    let request: QueryRequest = serde_json::from_value(body.clone()).unwrap();
    engine
        .read(None, |conn| {
            let started = Instant::now();
            let relation = filtered(conn, &Target::Sql(sql.to_owned()), &request).unwrap();
            let is_rowid = relation.sql.contains("WHERE rowid IN (");
            let query = format!(
                "SELECT {} FROM {}",
                select(&relation.columns, is_rowid),
                relation.sql
            );
            let params = duckdb::params_from_iter(relation.params.iter().map(cell));
            let _: i64 = conn.query_row(&query, params, |row| row.get(0)).unwrap();
            (is_rowid, started.elapsed())
        })
        .unwrap()
}

fn median_n(runs: usize, mut run: impl FnMut() -> Duration) -> Duration {
    run();
    median((0..runs).map(|_| run()).collect())
}

/// Columns whose source has NULLs: on the NULL fixture every column but `id` and `sku`.
fn null_counts(
    columns: &[quark_core::shared::columns::ColumnMeta],
    is_rowid: bool,
    has_nulls: bool,
) -> String {
    let nullable = columns
        .iter()
        .filter(|meta| !is_rowid || (has_nulls && meta.name != "id" && meta.name != "sku"))
        .map(|meta| {
            format!(
                "avg(CASE WHEN {} IS NULL THEN 1.0 ELSE 0.0 END)",
                quote_ident(&meta.name)
            )
        });
    std::iter::once("count(*)".to_owned())
        .chain(nullable)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Records count, stats and first page at both widths for the View `view` writes over each source.
#[allow(clippy::too_many_arguments)]
fn measure(
    runtime: &tokio::runtime::Runtime,
    case: &str,
    pair: [&Source; 2],
    has_nulls: bool,
    view: &dyn Fn(&Source) -> String,
    key: Option<&str>,
    sort: &str,
    runs: usize,
) {
    let mut times = Vec::new();
    let mut routes = Vec::new();
    for source in pair {
        let sql = view(source);
        let mut is_rowid = false;
        let count = median_n(runs, || {
            let (rowid, elapsed) = timed_relation(source, &sql, &body(key, sort), &|_, _| {
                "count(*)".to_owned()
            });
            is_rowid = rowid;
            elapsed
        });
        let stats = median_n(runs, || {
            let select = |columns: &[_], rowid| null_counts(columns, rowid, has_nulls);
            timed_relation(source, &sql, &body(key, sort), &select).1
        });
        let page = median_n(runs, || {
            timed_sql_page(runtime, &source.view_node, &sql, body(key, sort))
        });
        routes.push(if is_rowid { "rowid" } else { "generic" });
        times.push([count, stats, page]);
    }
    for (index, step) in ["count", "stats", "page"].iter().enumerate() {
        let narrow = times[0][index].as_secs_f64() * 1000.0;
        let wide = times[1][index].as_secs_f64() * 1000.0;
        println!(
            "{case:<44} {step:<6} {narrow:>9.1} {wide:>9.1} {:>6.2}x  {}/{}",
            wide / narrow,
            routes[0],
            routes[1]
        );
    }
}

fn header(title: &str) {
    println!(
        "\n{title}\n{:<44} {:<6} {:>9} {:>9} {:>7}  route",
        "case", "step", "8 ms", "52 ms", "ratio"
    );
}

#[test]
#[ignore = "SPL-22 baselines; run with --ignored --nocapture"]
fn spl22_case1_cell_edit() {
    let _serial = SERIAL.blocking_lock();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = [&sources().narrow, &sources().wide];
    header("case 1: cell edit (no NULLs)");
    let plain = |source: &Source| source.view_sql.clone();
    measure(
        &runtime,
        "plain View, dedupe grp (reference)",
        pair,
        false,
        &plain,
        Some("grp"),
        "price",
        5,
    );
    measure(
        &runtime,
        "plain View, dedupe sku (reference)",
        pair,
        false,
        &plain,
        Some("sku"),
        "price",
        5,
    );
    measure(
        &runtime,
        "cell edit, dedupe grp",
        pair,
        false,
        &cell_edit,
        Some("grp"),
        "price",
        3,
    );
    measure(
        &runtime,
        "cell edit, dedupe sku",
        pair,
        false,
        &cell_edit,
        Some("sku"),
        "price",
        3,
    );
    measure(
        &runtime,
        "cell edit, no dedupe",
        pair,
        false,
        &cell_edit,
        None,
        "price",
        3,
    );
}

#[test]
#[ignore = "SPL-22 baselines; run with --ignored --nocapture"]
fn spl22_case2_macros() {
    let _serial = SERIAL.blocking_lock();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let pair = [&sources().narrow, &sources().wide];
    header("case 2: macro formulas (no NULLs)");
    let formulas = [
        ("nullif(\"qty\", 0)", "nullif"),
        ("date_add(\"ordered\", INTERVAL 1 DAY)", "date_add"),
        ("split_part(\"sku\", '-', 2)", "split_part"),
        ("fdiv(\"price\", 2)", "fdiv"),
        ("fmod(\"price\", 7)", "fmod"),
        ("list_append([\"qty\"], \"grp\")", "list_append"),
        ("floor(\"price\" / 2)", "fdiv expanded (reference)"),
    ];
    for (expression, name) in formulas {
        let view = |source: &Source| formula(source, 3, expression, "m");
        measure(
            &runtime,
            &format!("{name}, dedupe grp"),
            pair,
            false,
            &view,
            Some("grp"),
            "price",
            3,
        );
    }
    for (expression, name) in [formulas[3], formulas[6]] {
        let view = |source: &Source| formula(source, 3, expression, "m");
        measure(
            &runtime,
            &format!("{name}, dedupe sku"),
            pair,
            false,
            &view,
            Some("sku"),
            "price",
            3,
        );
    }
}

#[test]
#[ignore = "SPL-22 baselines; run with --ignored --nocapture"]
fn spl22_case3_nulls() {
    let _serial = SERIAL.blocking_lock();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let nulls = null_sources();
    let pair = [&nulls[0], &nulls[1]];
    header("case 3: plain View, ~5% NULLs per column");
    let plain = |source: &Source| source.view_sql.clone();
    measure(
        &runtime,
        "NULLs, dedupe sku (unique)",
        pair,
        true,
        &plain,
        Some("sku"),
        "price",
        5,
    );
    measure(
        &runtime,
        "NULLs, dedupe grp (51 kept)",
        pair,
        true,
        &plain,
        Some("grp"),
        "price",
        5,
    );
    measure(
        &runtime,
        "NULLs, no dedupe (reference)",
        pair,
        true,
        &plain,
        None,
        "price",
        5,
    );
    let no_nulls = [&sources().narrow, &sources().wide];
    measure(
        &runtime,
        "no NULLs, no dedupe (reference)",
        no_nulls,
        false,
        &plain,
        None,
        "price",
        5,
    );
}
