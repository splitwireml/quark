//! One quantile list per numeric column (SPL-24 T3, plan R3): the spec section 9 stats and box
// chart cases, at the tighter caps the list buys. Today they take 105 and 55 ms (plan §1, perf
// profile, idle on the development Mac); with one `quantile_cont(x, [0.25, 0.5, 0.75])` they take
// about 75 and 44 ms.

use super::*;

const STATS_CAP: Duration = ms(90);
const BOX_CAP: Duration = ms(50);

#[tokio::test(flavor = "multi_thread")]
#[ignore = "timings depend on the machine; run with --ignored in the perf profile"]
async fn stats_with_one_quantile_list_meet_their_cap() {
    let _serial = SERIAL.lock().await;
    let perf = perf();
    let uri = format!("{}/columns/price/stats", perf.base());
    // The spec case's `qty` filter, plus a fresh `id` filter that keeps every row, so no run is a
    // response-cache hit left by `stats_meet_their_cap`.
    json_case(perf, "stats, one quantile list", STATS_CAP, |run| {
        let mut filters = fresh_filter();
        let qty = json!({"column": "qty", "operator": ">", "value": 10 + run});
        filters.as_array_mut().unwrap().push(qty);
        ("POST", uri.clone(), Some(json!({ "filters": filters })))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "timings depend on the machine; run with --ignored in the perf profile"]
async fn box_chart_with_one_quantile_list_meets_its_cap() {
    let _serial = SERIAL.lock().await;
    let spec = json!({"chart": "box", "encodings": {"value": "price", "group": "region"}});
    chart_case(perf(), "box chart, one quantile list", BOX_CAP, spec).await;
}
