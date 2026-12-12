//! One-row sparse sheets at the width limit (SPL-24 T5 and T8, plan R7, ledger L105 Q2 and Q6).
// Values sit in A1 and in the last column. `measure` binds 16-column batches, so 4,096 columns
// confirm; one more is refused with a 422 before staging. These run in CI as the width's
// correctness checks, and `perf_acceptance/workbook_measure.rs` holds the timing cap of 4,096.
// Every test takes `SERIAL` first: imports queue on one process-wide lock, so a refusal running
// beside another test's import waits out that import and times it, not its own work (T8 diagnosis).
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Request, header};
use http_body_util::BodyExt;
use quark_core::features::sources::uploads::register_upload;
use quark_core::runtime::AppState;
use quark_core::runtime::dirs::Dirs;
use rust_xlsxwriter::Workbook;
use serde_json::{Value, json};
use tokio::sync::Mutex;
use tower::ServiceExt;

static SERIAL: Mutex<()> = Mutex::const_new(());

/// Uploads a one-row sheet `columns` wide under `root` and confirms it: the status, the body and
/// how long the confirm took.
async fn confirm_sheet_of(root: &Path, columns: u16) -> (u16, String, Duration) {
    let workbook = root.join("wide.xlsx");
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Wide").unwrap();
    sheet.write_string(0, 0, "first").unwrap();
    sheet.write_string(0, columns - 1, "last").unwrap();
    book.save(&workbook).unwrap();
    let state = AppState::load(Dirs {
        data: root.join("data"),
        cache: root.join("cache"),
    })
    .unwrap();
    let staged = register_upload(&state, None, "wide", "wide.xlsx", &workbook).unwrap();
    assert_eq!(staged["sheets"], json!(["Wide"]));
    let request = Request::builder()
        .method("POST")
        .uri("/api/nodes/upload/wide/confirm")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({"sheets": ["Wide"]}).to_string()))
        .unwrap();

    let started = Instant::now();
    let response = quark_core::router(state).oneshot(request).await.unwrap();
    let elapsed = started.elapsed();

    let status = response.status().as_u16();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        String::from_utf8_lossy(&bytes).into_owned(),
        elapsed,
    )
}

/// Every file under `dir`, or none when it doesn't exist.
fn files_under(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                files_under(&path)
            } else {
                vec![path.display().to_string()]
            }
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn sparse_sheet_of_4096_columns_confirms() {
    let _serial = SERIAL.lock().await;
    let root = tempfile::tempdir().unwrap();

    let (status, body, _) = confirm_sheet_of(root.path(), 4_096).await;

    assert_eq!(status, 200, "{body}");
}

/// SPL-24 T8: one column past the limit is a 422 that names it, refused before staging: in under
/// half the time a 4,096-column confirm takes on the same machine (a refusal that staged first
/// would take about as long), and with no workbook cache written.
#[tokio::test(flavor = "multi_thread")]
async fn sparse_sheet_of_4097_columns_is_refused_before_staging() {
    let _serial = SERIAL.lock().await;
    let baseline_root = tempfile::tempdir().unwrap();
    let (baseline_status, baseline_body, staged) =
        confirm_sheet_of(baseline_root.path(), 4_096).await;
    assert_eq!(baseline_status, 200, "{baseline_body}");
    let root = tempfile::tempdir().unwrap();

    let (status, body, elapsed) = confirm_sheet_of(root.path(), 4_097).await;

    assert_eq!(status, 422, "{body}");
    let detail = serde_json::from_str::<Value>(&body).unwrap()["detail"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(detail.contains("4,096"), "{detail}");
    assert!(detail.contains("column"), "{detail}");
    assert!(
        elapsed < staged / 2,
        "refused after {elapsed:?} against a {staged:?} confirm, so the sheet was staged first"
    );
    let cache = files_under(&root.path().join("cache").join("columnar"));
    assert!(cache.is_empty(), "a workbook cache was left: {cache:?}");
}
