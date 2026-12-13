//! Two-phase workbook measure, 16 columns per batch (SPL-24 T5, plan R6, R7). Today, idle in the
// perf profile on the development Mac, the spec section 9 confirm (100,000 x 10) takes about 1.80 s
// and a one-row sparse sheet of 4,096 columns about 3.7 s, most of it DuckDB binding `measure`.
// Each case runs on its own state, so the 2M-row CSV fixture is not built.

use super::routes::write_workbook;
use super::*;

const CONFIRM_CAP: Duration = Duration::from_millis(1600);
const WIDE_CAP: Duration = Duration::from_millis(2500);

/// A fresh app and state over an emptied `root`.
fn fresh(root: &Path) -> (Router, AppState) {
    let _ = std::fs::remove_dir_all(root);
    std::fs::create_dir_all(root).unwrap();
    let dirs = Dirs {
        data: root.join("data"),
        cache: root.join("cache"),
    };
    let state = AppState::load(dirs).unwrap();
    (quark_core::router(state.clone()), state)
}

/// Confirms the first sheet of a fresh copy of `workbook` three times and returns the times.
async fn confirm_samples(case: &str, workbook: &Path) -> Vec<Duration> {
    let root = workbook.parent().unwrap();
    let (app, state) = fresh(&root.join("state"));
    let mut samples = Vec::new();
    for run in 0..3 {
        let stage = format!("{case}{run}");
        let staged = root.join(format!("{stage}.xlsx"));
        std::fs::copy(workbook, &staged).unwrap();
        let name = format!("{stage}.xlsx");
        let public = register_upload(&state, None, &stage, &name, &staged).unwrap();
        let body = json!({"sheets": public["sheets"].as_array().unwrap()[..1]});
        let uri = format!("/api/nodes/upload/{stage}/confirm");
        samples.push(timed(&app, "POST", &uri, Some(body), "application/json").await);
    }
    samples
}

fn case_root(case: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("spl24-t5-{case}"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "timings depend on the machine; run with --ignored in the perf profile"]
async fn workbook_confirm_with_two_phase_measure_meets_its_cap() {
    let _serial = SERIAL.lock().await;
    let root = case_root("confirm");
    let workbook = root.join("orders.xlsx");
    write_workbook(&workbook);
    let samples = confirm_samples("orders", &workbook).await;
    assert_cap("workbook confirm, 100,000 x 10", samples, CONFIRM_CAP);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "timings depend on the machine; run with --ignored in the perf profile"]
async fn sparse_sheet_of_4096_columns_confirms_within_its_cap() {
    let _serial = SERIAL.lock().await;
    let root = case_root("wide");
    let workbook = root.join("wide.xlsx");
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Wide").unwrap();
    sheet.write_string(0, 0, "first").unwrap();
    sheet.write_string(0, 4095, "last").unwrap();
    book.save(&workbook).unwrap();
    let samples = confirm_samples("wide", &workbook).await;
    assert_cap("sparse sheet, 4,096 columns", samples, WIDE_CAP);
}
