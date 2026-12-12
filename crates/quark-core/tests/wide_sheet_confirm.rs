//! A one-row sparse sheet 4,096 columns wide confirms (SPL-24 T5, plan R7, L105 Q6).
// Values sit in A1 and in the last column. Today `measure` binds 64-column batches, whose binding
// cost grows with the square of the batch; this runs in CI as the width's correctness check, and
// `perf_acceptance/workbook_measure.rs` holds its timing cap.
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{Request, header};
use http_body_util::BodyExt;
use quark_core::features::sources::uploads::register_upload;
use quark_core::runtime::AppState;
use quark_core::runtime::dirs::Dirs;
use rust_xlsxwriter::Workbook;
use serde_json::json;
use tower::ServiceExt;

#[tokio::test(flavor = "multi_thread")]
async fn sparse_sheet_of_4096_columns_confirms() {
    let root = tempfile::tempdir().unwrap();
    let workbook = root.path().join("wide.xlsx");
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Wide").unwrap();
    sheet.write_string(0, 0, "first").unwrap();
    sheet.write_string(0, 4095, "last").unwrap();
    book.save(&workbook).unwrap();
    let state = AppState::load(Dirs {
        data: root.path().join("data"),
        cache: root.path().join("cache"),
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

    let response = quark_core::router(state).oneshot(request).await.unwrap();

    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&bytes));
}
