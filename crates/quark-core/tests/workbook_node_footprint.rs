//! What a confirmed workbook node keeps in memory (SPL-24 T10, plan R8, N5). Today every sheet is
// copied into the node's in-memory database: plan R8 measured five confirms of a 100,000 x 10
// workbook taking the footprint from 3.7 to 158 MB, about 19 MB per node. With the cache attached
// READ_ONLY the node keeps no copy. The CI case reads DuckDB's own memory per node on a smaller
// sheet; the ignored case measures the process footprint at the plan's size.
#![allow(clippy::unwrap_used)]

use std::path::Path;
#[cfg(target_os = "macos")]
use std::process::Command;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use http_body_util::BodyExt;
use quark_core::features::sources::uploads::register_upload;
use quark_core::runtime::AppState;
use quark_core::runtime::dirs::Dirs;
use rust_xlsxwriter::Workbook;
use serde_json::json;
use tower::ServiceExt;

const COLUMNS: u16 = 10;
const NODES: usize = 5;

/// `rows` x 10, alternating text and number columns: the shape of the perf suite's workbook.
fn write_workbook(path: &Path, rows: u32) {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet_with_constant_memory().unwrap();
    sheet.set_name("Orders").unwrap();
    for column in 0..COLUMNS {
        sheet
            .write_string(0, column, format!("column_{column}"))
            .unwrap();
    }
    for row in 0..rows {
        for column in 0..COLUMNS {
            let at = row + 1;
            if column % 2 == 1 {
                let value = f64::from(row * u32::from(COLUMNS) + u32::from(column));
                sheet.write_number(at, column, value).unwrap();
            } else {
                sheet
                    .write_string(at, column, format!("value {row}-{column}"))
                    .unwrap();
            }
        }
    }
    book.save(path).unwrap();
}

/// Confirms a fresh copy of `workbook` as node `name`.
async fn confirm(app: &Router, state: &AppState, workbook: &Path, name: &str) {
    let staged = workbook.with_file_name(format!("{name}.xlsx"));
    std::fs::copy(workbook, &staged).unwrap();
    register_upload(state, None, name, &format!("{name}.xlsx"), &staged).unwrap();
    let request = Request::post(format!("/api/nodes/upload/{name}/confirm"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({"sheets": ["Orders"]}).to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
}

fn fresh(root: &Path) -> (Router, AppState) {
    let state = AppState::load(Dirs {
        data: root.join("data"),
        cache: root.join("cache"),
    })
    .unwrap();
    (quark_core::router(state.clone()), state)
}

/// Bytes DuckDB holds for node `name`'s engine, all tags together.
fn duckdb_bytes(state: &AppState, name: &str) -> i64 {
    let engine = state.engine_for_node(name).unwrap();
    engine
        .primary()
        .conn
        .query_row(
            "SELECT coalesce(sum(memory_usage_bytes), 0)::BIGINT FROM duckdb_memory()",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

/// Today a 20,000 x 10 node holds 6.8 MB (6,819,840 bytes) in DuckDB (recorded before T10); with the
/// cache attached it must hold under a quarter of that. Loose on purpose: buffer-pool blocks the
/// confirm read from the cache may still count.
const ROWS_CI: u32 = 20_000;
const TODAY_BYTES: i64 = 6_819_840;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "SPL-24 T10: red until workbook nodes attach their cache"]
async fn workbook_nodes_keep_no_copy_of_their_sheets_in_duckdb() {
    let root = tempfile::tempdir().unwrap();
    let workbook = root.path().join("orders.xlsx");
    write_workbook(&workbook, ROWS_CI);
    let (app, state) = fresh(root.path());

    let mut per_node = Vec::new();
    for node in 0..NODES {
        let name = format!("orders{node}");
        confirm(&app, &state, &workbook, &name).await;
        per_node.push(duckdb_bytes(&state, &name));
    }

    println!("DuckDB bytes per node, {ROWS_CI} x {COLUMNS}: {per_node:?}");
    for bytes in per_node {
        assert!(
            bytes < TODAY_BYTES / 4,
            "a node holds {bytes} bytes; today's copy is about {TODAY_BYTES}"
        );
    }
}

/// The process footprint in bytes, from macOS's `footprint` tool.
#[cfg(target_os = "macos")]
fn footprint() -> f64 {
    let output = Command::new("/usr/bin/footprint")
        .arg(std::process::id().to_string())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text
        .lines()
        .find(|line| line.contains("Footprint:"))
        .unwrap_or_else(|| panic!("no footprint in {text}"));
    let mut words = line.split("Footprint:").nth(1).unwrap().split_whitespace();
    let value: f64 = words.next().unwrap().parse().unwrap();
    let unit = match words.next().unwrap() {
        "B" => 1.0,
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        other => panic!("unit {other}"),
    };
    value * unit
}

/// Plan R8's case: five confirms of 100,000 x 10. Recorded before T10, run alone in the test
/// profile on the development Mac: 18.5 and 18.2 MB per node (plan R8: about 19). The cap asks for
/// under a third of that. Run alone: other tests in the process move the footprint.
#[cfg(target_os = "macos")]
const ROWS_PERF: u32 = 100_000;
#[cfg(target_os = "macos")]
const TODAY_MB_PER_NODE: f64 = 19.0;
#[cfg(target_os = "macos")]
const CAP_MB_PER_NODE: f64 = 6.0;

#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "process footprint depends on the machine; run alone with --ignored on the development Mac"]
async fn five_workbook_nodes_grow_the_footprint_well_under_todays_19_mb_each() {
    let root = tempfile::tempdir().unwrap();
    let workbook = root.path().join("orders.xlsx");
    write_workbook(&workbook, ROWS_PERF);
    let (app, state) = fresh(root.path());
    // The first confirm pays for code, pools and allocator arenas; measure the next four.
    confirm(&app, &state, &workbook, "orders0").await;
    let before = footprint();

    for node in 1..NODES {
        confirm(&app, &state, &workbook, &format!("orders{node}")).await;
    }

    let per_node = (footprint() - before) / (NODES - 1) as f64 / (1024.0 * 1024.0);
    println!(
        "footprint per workbook node, {ROWS_PERF} x {COLUMNS}: {per_node:.1} MB \
         (today about {TODAY_MB_PER_NODE} MB, cap {CAP_MB_PER_NODE} MB)"
    );
    assert!(
        per_node < CAP_MB_PER_NODE,
        "each node grows the footprint by {per_node:.1} MB"
    );
}
