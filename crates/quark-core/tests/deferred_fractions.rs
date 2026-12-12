//! Deferred null fractions (SPL-22 T4, plan option 3b, ledger L83(b), L85 Q3).
// A deduped, sorted or filtered page over a cached target keeps fractions inline at most 100
// rows or the target has at most 100,000 rows. Past both bounds the page sends `null` for every
// column the source has NULLs in, 0.0 for the NULL-free ones and the exact total, and the follow-up
// (`run_null_fractions`) fills the pending ones. The fixture's `n` is a function of the dedupe key,
// so its fraction over the kept rows is exact whichever row of a group is kept.
#![allow(clippy::unwrap_used)]

use std::sync::atomic::Ordering;

use duckdb::Connection;
use quark_core::features::pages::model::{Format, PageBody};
use quark_core::features::pages::service::{run_null_fractions, run_page};
use quark_core::relation::request::QueryRequest;
use quark_core::relation::target::Target;
use quark_core::runtime::engine::{Engine, EngineKind};
use quark_core::shared::ids::dataset_id;
use serde_json::{Value, json};

/// A cached View `main.t` of `rows` rows: `id` and `k` (i % 1000) have no NULLs; `k100` is
/// i % 100 and `grp` is i % 1000; `n` is NULL for a quarter of the `k` groups and `n100` for a quarter of the `k100` ones.
fn engine(rows: u64) -> Engine {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&format!(
        r#"
        ATTACH ':memory:' AS "cache_0123456789abcdef";
        CREATE TABLE "cache_0123456789abcdef".main.data AS
            SELECT i AS id, i % 1000 AS k, i % 100 AS k100, i % 1000 AS grp,
                   CASE WHEN (i % 1000) % 4 = 0 THEN NULL ELSE i % 1000 END AS n,
                   CASE WHEN (i % 100) % 4 = 0 THEN NULL ELSE i % 100 END AS n100
            FROM range({rows}) r(i);
        CREATE VIEW main.t AS SELECT * FROM "cache_0123456789abcdef".main.data;
        COMMENT ON VIEW main.t IS 'quark:columnar:"cache_0123456789abcdef".main.data';
        "#
    ))
    .unwrap();
    let kind = EngineKind::Node {
        node_id: "deferred".into(),
    };
    Engine::new(kind, conn).unwrap()
}

fn targets() -> [Target; 2] {
    [
        Target::Dataset(dataset_id("main", "t")),
        Target::Sql("SELECT * FROM main.t".into()),
    ]
}

fn request(body: Value) -> QueryRequest {
    serde_json::from_value(body).unwrap()
}

fn deduped(key: &str, page: i64) -> QueryRequest {
    request(json!({"page": page, "dedupe_columns": [key]}))
}

fn page(engine: &Engine, target: &Target, request: &QueryRequest) -> Value {
    let body = engine
        .read(None, |conn| {
            run_page(engine, conn, target, request, Format::Json)
        })
        .unwrap()
        .unwrap();
    let PageBody::Json(body) = body else {
        panic!("expected JSON")
    };
    body
}

fn follow_up(engine: &Engine, target: &Target, request: &QueryRequest) -> Value {
    let stats = engine
        .read(None, |conn| {
            run_null_fractions(engine, conn, target, request)
        })
        .unwrap()
        .unwrap();
    serde_json::to_value(stats).unwrap()
}

/// Each column's `null_fraction`, by name.
fn fractions(body: &Value) -> Vec<(String, Value)> {
    body["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|column| {
            let name = column["name"].as_str().unwrap().to_owned();
            (name, column["null_fraction"].clone())
        })
        .collect()
}

fn fraction(body: &Value, name: &str) -> Value {
    fractions(body)
        .into_iter()
        .find(|(column, _)| column == name)
        .unwrap()
        .1
}

fn count_queries(engine: &Engine) -> u64 {
    engine.counters.count_queries.load(Ordering::Relaxed)
}

#[test]
fn deduped_page_over_100_kept_rows_defers_nullable_fractions() {
    for target in targets() {
        let engine = engine(150_000);
        let body = page(&engine, &target, &deduped("k", 1));
        assert_eq!(body["total_rows"], 1000, "{target:?}");
        assert_eq!(body["total_pages"], 10, "{target:?}");
        assert_eq!(body["rows"].as_array().unwrap().len(), 100, "{target:?}");
        for name in ["n", "n100"] {
            assert_eq!(fraction(&body, name), Value::Null, "{name} {target:?}");
        }
        for name in ["id", "k", "k100"] {
            assert_eq!(fraction(&body, name), json!(0.0), "{name} {target:?}");
        }
    }
}

#[test]
fn follow_up_fills_the_deferred_fractions_exactly() {
    for target in targets() {
        let engine = engine(150_000);
        let request = deduped("k", 1);
        let pending = page(&engine, &target, &request);
        let stats = follow_up(&engine, &target, &request);
        assert_eq!(stats["total_rows"], 1000, "{target:?}");
        assert_eq!(fraction(&stats, "n"), json!(0.25), "{target:?}");
        assert_eq!(fraction(&stats, "n100"), json!(0.25), "{target:?}");
        for name in ["id", "k", "k100"] {
            assert_eq!(fraction(&stats, name), json!(0.0), "{name} {target:?}");
        }
        let names = |body: &Value| {
            fractions(body)
                .into_iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&stats), names(&pending), "{target:?}");
    }
}

#[test]
fn follow_up_matches_the_inline_fractions_of_a_small_target() {
    for target in targets() {
        // 100,000 rows is within the bound, so this page measures inline what the follow-up would.
        let small = engine(100_000);
        let request = deduped("k", 1);
        let inline = page(&small, &target, &request);
        assert_eq!(fraction(&inline, "n"), json!(0.25), "{target:?}");
        assert_eq!(
            follow_up(&small, &target, &request)["columns"],
            inline["columns"]
        );

        let large = engine(150_000);
        page(&large, &target, &request);
        let deferred = follow_up(&large, &target, &request);
        assert_eq!(deferred["columns"], inline["columns"], "{target:?}");
    }
}

#[test]
fn next_page_reads_the_follow_up_from_the_stats_cache() {
    for target in targets() {
        let engine = engine(150_000);
        page(&engine, &target, &deduped("k", 1));
        let stats = follow_up(&engine, &target, &deduped("k", 1));
        let before = count_queries(&engine);
        let second = page(&engine, &target, &deduped("k", 2));
        assert_eq!(count_queries(&engine), before, "{target:?}");
        assert_eq!(second["columns"], stats["columns"], "{target:?}");
        assert_eq!(second["total_rows"], 1000, "{target:?}");
        assert_eq!(fraction(&second, "n"), json!(0.25), "{target:?}");
    }
}

#[test]
fn deduped_page_of_at_most_100_kept_rows_stays_inline() {
    for target in targets() {
        let engine = engine(150_000);
        let body = page(&engine, &target, &deduped("k100", 1));
        assert_eq!(body["total_rows"], 100, "{target:?}");
        assert_eq!(fraction(&body, "n100"), json!(0.25), "{target:?}");
        assert_eq!(fraction(&body, "n"), json!(0.25), "{target:?}");
        assert_eq!(fraction(&body, "id"), json!(0.0), "{target:?}");
    }
}

#[test]
fn deduped_page_of_a_target_of_at_most_100_000_rows_stays_inline() {
    for target in targets() {
        let engine = engine(100_000);
        let body = page(&engine, &target, &deduped("k", 1));
        assert_eq!(body["total_rows"], 1000, "{target:?}");
        assert_eq!(fraction(&body, "n"), json!(0.25), "{target:?}");
        assert_eq!(fraction(&body, "n100"), json!(0.25), "{target:?}");
    }
}

#[test]
fn undeduped_filtered_page_defers_fractions_then_follow_up_matches_inline() {
    // SPL-24 T2 extends T1's source profile and pending path to filtered cache pages.
    for target in targets() {
        let small = engine(100_000);
        let engine = engine(150_000);
        let filtered = request(json!({
            "filters": [{"column": "id", "operator": "<", "value": 4000}],
        }));
        let body = page(&engine, &target, &filtered);
        assert_eq!(body["total_rows"], 4000, "{target:?}");
        assert_eq!(fraction(&body, "n"), Value::Null, "{target:?}");
        assert_eq!(fraction(&body, "n100"), Value::Null, "{target:?}");
        assert_eq!(fraction(&body, "id"), json!(0.0), "{target:?}");
        let exact = follow_up(&engine, &target, &filtered);
        assert_eq!(exact["total_rows"], 4000, "{target:?}");
        assert_eq!(fraction(&exact, "n"), json!(0.25), "{target:?}");
        assert_eq!(fraction(&exact, "n100"), json!(0.25), "{target:?}");
        let inline = page(&small, &target, &filtered);
        assert_eq!(fractions(&exact), fractions(&inline), "{target:?}");
        assert_eq!(
            fractions(&page(&engine, &target, &filtered)),
            fractions(&exact),
            "{target:?}"
        );
    }
}

#[test]
fn follow_up_without_a_page_is_exact_and_reuses_its_cache() {
    for target in targets() {
        let engine = engine(150_000);
        let request = deduped("k", 1);
        let stats = follow_up(&engine, &target, &request);
        assert_eq!(fraction(&stats, "n"), json!(0.25));
        let before = count_queries(&engine);
        assert_eq!(follow_up(&engine, &target, &request), stats);
        assert_eq!(count_queries(&engine), before);
        assert_eq!(
            page(&engine, &target, &request)["columns"],
            stats["columns"]
        );
        assert_eq!(count_queries(&engine), before);
    }
}

#[test]
fn pending_source_nulls_can_resolve_to_zero_for_the_kept_rows() {
    for target in targets() {
        let engine = engine(150_000);
        let request = request(json!({
            "dedupe_columns": ["k"],
            "filters": [{"column": "n", "operator": "not_null"}],
        }));
        let pending = page(&engine, &target, &request);
        assert_eq!(pending["total_rows"], 750);
        assert_eq!(fraction(&pending, "n"), Value::Null);
        let stats = follow_up(&engine, &target, &request);
        assert_eq!(stats["total_rows"], 750);
        assert_eq!(fraction(&stats, "n"), json!(0.0));
    }
}

#[test]
fn undeduped_sorted_page_defers_fractions_then_follow_up_matches_inline() {
    for target in targets() {
        let sorted = request(json!({
            "filters": [{"column": "id", "operator": "<", "value": 4000}],
            "sorts": [{"column": "grp", "direction": "asc"}],
        }));
        let large = engine(150_000);
        let pending = page(&large, &target, &sorted);
        assert_eq!(pending["total_rows"], 4000, "{target:?}");
        for name in ["n", "n100"] {
            assert_eq!(fraction(&pending, name), Value::Null, "{name} {target:?}");
        }
        for name in ["id", "k", "k100", "grp"] {
            assert_eq!(fraction(&pending, name), json!(0.0), "{name} {target:?}");
        }
        let exact = follow_up(&large, &target, &sorted);
        assert_eq!(exact["total_rows"], 4000, "{target:?}");
        for name in ["n", "n100"] {
            assert_eq!(fraction(&exact, name), json!(0.25), "{name} {target:?}");
        }
        let small = engine(100_000);
        let inline = page(&small, &target, &sorted);
        assert_eq!(exact["columns"], inline["columns"], "{target:?}");
        assert_eq!(page(&large, &target, &sorted)["columns"], exact["columns"]);
    }
}

#[test]
fn undeduped_filtered_page_of_at_most_100_matches_stays_inline() {
    // SPL-24 T9, L83's bound: 100 matches is measured inline; 101 is deferred.
    for target in targets() {
        let engine = engine(150_000);
        let below = |bound: i64| {
            request(json!({"filters": [{"column": "id", "operator": "<", "value": bound}]}))
        };
        let inline = page(&engine, &target, &below(100));
        assert_eq!(inline["total_rows"], 100, "{target:?}");
        for name in ["n", "n100"] {
            assert_eq!(fraction(&inline, name), json!(0.25), "{name} {target:?}");
        }
        assert_eq!(fraction(&inline, "id"), json!(0.0), "{target:?}");
        let pending = page(&engine, &target, &below(101));
        assert_eq!(pending["total_rows"], 101, "{target:?}");
        assert_eq!(fraction(&pending, "n"), Value::Null, "{target:?}");
    }
}
