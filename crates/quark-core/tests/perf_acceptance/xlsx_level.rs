//! XLSX zip level 3 (SPL-24 T4, plan R5, L105 Q4): the spec section 9 XLSX export of 1,000,000
// rows at the tighter cap level 3 buys. Today it takes about 5.0 s (plan §1, perf profile, idle on
// the development Mac), 61 % of it deflating at level 6; level 3 deflates the sheet in under half
// the time.

use super::*;

const XLSX_CAP: Duration = Duration::from_millis(4200);

#[tokio::test(flavor = "multi_thread")]
#[ignore = "timings depend on the machine; run with --ignored in the perf profile"]
async fn xlsx_export_at_zip_level_3_meets_its_cap() {
    let _serial = SERIAL.lock().await;
    let perf = perf();
    let mut samples = Vec::new();
    for _ in 0..3 {
        let body = perf.export_body("xlsx", 1_000_000);
        samples.push(timed(&perf.app, "POST", "/api/exports", Some(body), "*/*").await);
    }
    assert_cap("xlsx export, 1M rows, zip level 3", samples, XLSX_CAP);
}
