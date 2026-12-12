//! CSV encoder rewrite (SPL-24 T6, plan R4): the spec section 9 CSV export of 2,000,000 rows at the
// tighter cap that encoding cells straight into a reused buffer buys. Today it takes about 2.4 s
// (plan §1, perf profile, idle on the development Mac), 72 % of it building a String per cell and
// per line. Byte identity with Python is `tests/test_csv_export_parity.py`.

use super::*;

const CSV_CAP: Duration = Duration::from_millis(1600);

#[tokio::test(flavor = "multi_thread")]
#[ignore = "timings depend on the machine; run with --ignored in the perf profile"]
async fn csv_export_with_the_buffered_encoder_meets_its_cap() {
    let _serial = SERIAL.lock().await;
    let perf = perf();
    let mut samples = Vec::new();
    for _ in 0..3 {
        let body = perf.export_body("csv", ROWS);
        samples.push(timed(&perf.app, "POST", "/api/exports", Some(body), "*/*").await);
    }
    assert_cap("csv export, 2M rows, buffered encoder", samples, CSV_CAP);
}
