//! A sort tie-break's relative cost grows by at most 1.2x from 8 to 52 columns (SPL-21, L22).
// Dataset pages also stay within 1.5x of their original SQL baseline (L24). Both routes retain
// the 2,000ms cap. The old SQL below runs directly, without a production toggle: count/null
// fractions, then the user's sort and LIMIT/OFFSET, with no hidden tie-break or result cache.
// The 2M-row fixtures and the interleaved median-of-seven are shared with SPL-13's dedupe width
// checks. The case runs once `QUARK_PERF_WIDTH` is set (see `widths`).

use super::dedupe::{Source, interleaved, sources, timed_sql_page};
use super::*;
use arrow::ipc::writer::StreamWriter;
use quark_core::relation::describe::describe;
use quark_core::shared::sql::quote_ident;

const PAGE_CAP_MS: f64 = 2_000.0;
const MAX_RELATIVE_WIDTH: f64 = 1.2;
const MAX_DATASET_OVERHEAD: f64 = 1.5;

/// Page `page` of 100 rows sorted by `grp` descending, behind a filter no earlier request used.
fn by_group(page: i64) -> Value {
    let fresh = FRESH.fetch_add(1, Ordering::Relaxed);
    json!({
        "page": page,
        "page_size": 100,
        "filters": [{"column": "id", "operator": ">", "value": -1 - fresh}],
        "sorts": [{"column": "grp", "direction": "desc"}],
    })
}

/// Runs the pre-SPL-21 SQL directly, including its uncached count/null scan and Arrow encoding.
/// Omits HTTP/response metadata overhead, making this a conservative baseline for the new route.
fn timed_original_page(source: &Source, sql_view: bool, page: i64) -> Duration {
    let node = if sql_view {
        &source.view_node
    } else {
        source.node
    };
    let engine = sources().state.engine_for_node(node).unwrap();
    let table = if sql_view {
        format!("({})", source.view_sql)
    } else {
        source.table.clone()
    };
    let body = by_group(page);
    let floor = body["filters"][0]["value"].as_i64().unwrap();
    let started = Instant::now();
    engine
        .read(None, |conn| {
            let columns = describe(conn, &table, &[]).unwrap();
            let relation = format!("(SELECT * FROM {table} WHERE \"id\" > {floor})");
            let aggregates = std::iter::once("count(*)".to_owned())
                .chain(columns.iter().map(|meta| {
                    format!(
                        "avg(CASE WHEN {} IS NULL THEN 1.0 ELSE 0.0 END)",
                        quote_ident(&meta.name)
                    )
                }))
                .collect::<Vec<_>>()
                .join(", ");
            let rows: u64 = conn
                .query_row(&format!("SELECT {aggregates} FROM {relation}"), [], |row| row.get(0))
                .unwrap();
            assert_eq!(rows, ROWS);
            let query = format!(
                "SELECT * FROM (SELECT * FROM {relation} ORDER BY \"grp\" DESC) AS result LIMIT ? OFFSET ?"
            );
            let mut statement = conn.prepare(&query).unwrap();
            let arrow = statement.query_arrow([100, (page - 1) * 100]).unwrap();
            let mut bytes = Vec::new();
            let mut writer = StreamWriter::try_new(&mut bytes, &arrow.get_schema()).unwrap();
            let mut rows = 0;
            for batch in arrow {
                rows += batch.num_rows();
                writer.write(&batch).unwrap();
            }
            writer.finish().unwrap();
            assert_eq!(rows, 100);
        })
        .unwrap();
    started.elapsed()
}

/// Times one page of the dataset route: count, null fractions and Arrow rows.
pub(super) fn timed_dataset_page(source: &Source, body: &Value) -> Duration {
    let engine = sources().state.engine_for_node(source.node).unwrap();
    let target = Target::Dataset(source.dataset.clone());
    let request: QueryRequest = serde_json::from_value(body.clone()).unwrap();
    let started = Instant::now();
    let page = engine
        .read(None, |conn| {
            run_page(&engine, conn, &target, &request, Format::Arrow)
        })
        .unwrap()
        .unwrap();
    let elapsed = started.elapsed();
    let PageBody::Arrow(bytes) = page else {
        panic!("expected an Arrow page");
    };
    let rows: usize = StreamReader::try_new(Cursor::new(bytes), None)
        .unwrap()
        .map(|batch| batch.unwrap().num_rows())
        .sum();
    assert_eq!(rows, 100, "{}", source.node);
    elapsed
}

#[test]
fn sorted_view_with_ties_costs_the_same_at_8_and_52_columns() {
    let Some(widths) = widths() else { return };
    let _serial = SERIAL.blocking_lock();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let sources = sources();
    let mut measured = Vec::new();
    for (page, offset) in [(1, "0"), (10_001, "1,000,000")] {
        for sql_view in [false, true] {
            let original = interleaved(|source| timed_original_page(source, sql_view, page));
            let tied = interleaved(|source| {
                if sql_view {
                    timed_sql_page(
                        &runtime,
                        &source.view_node,
                        &source.view_sql,
                        by_group(page),
                    )
                } else {
                    timed_dataset_page(source, &by_group(page))
                }
            });
            let (narrow, wide) = ((original.0, tied.0), (original.1, tied.1));
            let route = if sql_view { "/sql" } else { "dataset" };
            let step = format!("{route}, sorted by grp: page at offset {offset}");
            measured.push((step, sql_view, narrow, wide));
        }
    }
    println!("\n(a) Width timings, information only (ms; 52/8 ratio):");
    println!(
        "{:<52} {:>9} {:>9} {:>7} {:>9} {:>9} {:>7}",
        "step", "old 8", "old 52", "ratio", "tied 8", "tied 52", "ratio"
    );
    for (step, _, (old8, tied8), (old52, tied52)) in &measured {
        println!(
            "{step:<52} {:>9.2} {:>9.2} {:>6.2}x {:>9.2} {:>9.2} {:>6.2}x",
            old8.as_secs_f64() * 1000.0,
            old52.as_secs_f64() * 1000.0,
            old52.as_secs_f64() / old8.as_secs_f64(),
            tied8.as_secs_f64() * 1000.0,
            tied52.as_secs_f64() * 1000.0,
            tied52.as_secs_f64() / tied8.as_secs_f64()
        );
    }
    println!("\n(b) Tie-broken/original ratios, gate (52/8 <= {MAX_RELATIVE_WIDTH}x):");
    println!(
        "{:<52} {:>9} {:>9} {:>9}",
        "step", "8 cols", "52 cols", "52 / 8"
    );
    let mut gates = Table::default();
    for (step, sql_view, (old8, tied8), (old52, tied52)) in measured {
        let factor8 = tied8.as_secs_f64() / old8.as_secs_f64();
        let factor52 = tied52.as_secs_f64() / old52.as_secs_f64();
        println!(
            "{step:<52} {factor8:>8.3}x {factor52:>8.3}x {:>8.3}x",
            factor52 / factor8
        );
        for (width, old, tied) in [(8, old8, tied8), (52, old52, tied52)] {
            gates.add(
                &format!("{step}, {width} columns: cap"),
                tied,
                Some(PAGE_CAP_MS),
            );
            if !sql_view {
                gates.add(
                    &format!("{step}, {width} columns: <=1.5x original"),
                    tied,
                    Some(old.as_secs_f64() * 1000.0 * MAX_DATASET_OVERHEAD),
                );
            }
        }
        gates.add(
            &format!("{step}: relative width <=1.2x"),
            tied52,
            Some(old52.as_secs_f64() * 1000.0 * factor8 * MAX_RELATIVE_WIDTH),
        );
    }
    // This row-preserving WHERE blocks the cache-projection classifier, exercising real fallback.
    println!("\nUncached SQL View all-column ties, absolute cost only (L27):");
    println!("{:<20} {:>12} {:>12}", "offset", "8 cols ms", "52 cols ms");
    for (page, offset) in [(1, "0"), (10_001, "1,000,000")] {
        let (narrow, wide) = interleaved(|source| {
            let sql = format!(
                "SELECT * FROM ({}) AS uncached WHERE \"id\" >= 0",
                source.view_sql
            );
            timed_sql_page(&runtime, &source.view_node, &sql, by_group(page))
        });
        println!(
            "{offset:<20} {:>12.2} {:>12.2}",
            narrow.as_secs_f64() * 1000.0,
            wide.as_secs_f64() * 1000.0
        );
    }
    println!("\nGrouped SQL View all-column ties, absolute cost only (L27):");
    println!("{:<20} {:>12} {:>12}", "offset", "8 cols ms", "52 cols ms");
    for (page, offset) in [(1, "0"), (10_001, "1,000,000")] {
        let (narrow, wide) = interleaved(|source| {
            let engine = sources.state.engine_for_node(&source.view_node).unwrap();
            let columns = engine
                .read(None, |conn| {
                    describe(conn, &format!("({})", source.view_sql), &[]).unwrap()
                })
                .unwrap();
            let select = columns
                .iter()
                .map(|meta| {
                    let column = quote_ident(&meta.name);
                    if matches!(meta.name.as_str(), "id" | "grp") {
                        column
                    } else {
                        format!("min({column}) AS {column}")
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            let sql = format!(
                "SELECT {select} FROM ({}) GROUP BY id, grp",
                source.view_sql
            );
            timed_sql_page(&runtime, &source.view_node, &sql, by_group(page))
        });
        println!(
            "{offset:<20} {:>12.2} {:>12.2}",
            narrow.as_secs_f64() * 1000.0,
            wide.as_secs_f64() * 1000.0
        );
    }
    gates.finish_widths(&widths);
}

// SPL-24 T1 (plan R1): a sorted, undeduped page reads the cached source stats, so on the no-NULL
// fixtures its null-fraction query measures no column. Measured before T1 (perf profile, idle):
// 11.5 -> 111.4 ms on the dataset route, 12.0 -> 109.0 ms on `/sql` (9.7x, 9.1x).
const SORTED_PAGE_CAP_MS: f64 = 30.0;
const SORTED_PAGE_RATIO: f64 = 2.0;

/// The first page sorted by `grp`, on the dataset route and on `/sql`, at 8 and 52 columns: each
/// within `SORTED_PAGE_CAP_MS` and the 52-column page within 2x of the 8-column one.
fn sorted_pages_by_width() -> Table {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut table = Table::default();
    for sql_view in [false, true] {
        let (narrow, wide) = interleaved(|source| {
            if sql_view {
                timed_sql_page(&runtime, &source.view_node, &source.view_sql, by_group(1))
            } else {
                timed_dataset_page(source, &by_group(1))
            }
        });
        let route = if sql_view { "/sql" } else { "dataset" };
        let step = format!("{route}, sorted by grp, not deduped: first page");
        table.add(
            &format!("{step}, 8 columns"),
            narrow,
            Some(SORTED_PAGE_CAP_MS),
        );
        table.add(
            &format!("{step}, 52 columns (30 VARCHAR)"),
            wide,
            Some(SORTED_PAGE_CAP_MS),
        );
        table.add(
            &format!("{step}, within 2x"),
            wide,
            Some(narrow.as_secs_f64() * 1000.0 * SORTED_PAGE_RATIO),
        );
    }
    table
}

/// CI (`QUARK_PERF_WIDTH=ratio`, debug): only the 2x ratio; `=all` adds the 30 ms caps.
#[test]
fn sorted_page_stats_cost_the_same_at_8_and_52_columns() {
    let Some(widths) = widths() else { return };
    let _serial = SERIAL.blocking_lock();
    sorted_pages_by_width().finish_widths(&widths);
}

/// The caps and the ratio, idle on the reference Mac in the perf profile (L104, L105).
#[test]
#[ignore = "timings depend on the machine; run idle with --ignored in the perf profile"]
fn sorted_pages_at_52_columns_meet_the_30_ms_cap() {
    let _serial = SERIAL.blocking_lock();
    sorted_pages_by_width().finish();
}
