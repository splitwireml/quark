//! A default-project workbook node answers pages, stats, null fractions and exports with the
// same values whether its sheets are copied into memory or read from the attached cache
// (SPL-24 T10, plan R8, N5). The expected answers were recorded before T10 from the copying
// node, in `tests/golden/workbook_node_values.json`; set `QUARK_RECORD_GOLDEN=1` to rewrite it.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use http_body_util::BodyExt;
use quark_core::features::sources::uploads::register_upload;
use quark_core::runtime::AppState;
use quark_core::runtime::dirs::Dirs;
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};
use serde_json::{Map, Value, json};
use tower::ServiceExt;

const ROWS: u32 = 250;
const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/golden/workbook_node_values.json"
);

/// Sheet `Mixed`: `id`, `name` (every 7th blank), `amount` (every 5th blank), `day`, `group`.
/// Sheet `Small`: two text rows.
fn write_workbook(path: &Path) {
    let mut book = Workbook::new();
    let date = Format::new().set_num_format("yyyy-mm-dd");
    let sheet = book.add_worksheet();
    sheet.set_name("Mixed").unwrap();
    for (column, name) in ["id", "name", "amount", "day", "group"].iter().enumerate() {
        sheet.write_string(0, column as u16, *name).unwrap();
    }
    for i in 1..=ROWS {
        sheet.write_number(i, 0, f64::from(i)).unwrap();
        if i % 7 != 0 {
            sheet
                .write_string(i, 1, format!("name {:03}", (i * 37) % ROWS))
                .unwrap();
        }
        if i % 5 != 0 {
            sheet
                .write_number(i, 2, f64::from((i * 7919) % 1000) / 8.0)
                .unwrap();
        }
        let day = ExcelDateTime::from_ymd(2024, (i % 12 + 1) as u8, (i % 28 + 1) as u8).unwrap();
        sheet.write_datetime_with_format(i, 3, &day, &date).unwrap();
        sheet
            .write_string(i, 4, ["north", "south", "east"][(i % 3) as usize])
            .unwrap();
    }
    let small = book.add_worksheet();
    small.set_name("Small").unwrap();
    small.write_string(0, 0, "word").unwrap();
    small.write_string(1, 0, "alpha").unwrap();
    small.write_string(2, 0, "beta").unwrap();
    book.save(path).unwrap();
}

async fn send(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (u16, Vec<u8>) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json")
        .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, bytes.to_vec())
}

async fn json_of(app: &Router, method: &str, uri: &str, body: Option<Value>) -> Value {
    let (status, bytes) = send(app, method, uri, body).await;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    assert_eq!(status, 200, "{method} {uri}: {text}");
    serde_json::from_slice(&bytes).unwrap()
}

/// Drops fields that differ between runs whatever the engine holds (timings).
fn stable(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(key, _)| !key.contains("elapsed") && !key.ends_with("_ms"))
                .map(|(key, value)| (key, stable(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(stable).collect()),
        other => other,
    }
}

/// Every answer the node gives, by case name.
async fn answers(app: &Router, node: &str) -> Map<String, Value> {
    let mut out = Map::new();
    let datasets = json_of(app, "GET", &format!("/api/nodes/{node}/datasets"), None).await;
    out.insert("datasets".into(), datasets.clone());
    let id_of = |name: &str| {
        datasets
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["name"] == name)
            .unwrap_or_else(|| panic!("no dataset {name} in {datasets}"))["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let mixed = format!("/api/nodes/{node}/datasets/{}", id_of("Mixed"));
    let small = format!("/api/nodes/{node}/datasets/{}", id_of("Small"));

    let pages = [
        ("page 1", json!({"page": 1, "page_size": 100})),
        ("page 3", json!({"page": 3, "page_size": 100})),
        (
            "sorted by amount desc, page 2",
            json!({"page": 2, "page_size": 100,
                   "sorts": [{"column": "amount", "direction": "desc"}]}),
        ),
        (
            "filtered amount > 60",
            json!({"page": 1, "page_size": 100,
                   "filters": [{"column": "amount", "operator": ">", "value": 60}]}),
        ),
        (
            "filtered and sorted by name",
            json!({"page": 1, "page_size": 50,
                   "filters": [{"column": "group", "operator": "=", "value": "north"}],
                   "sorts": [{"column": "name", "direction": "asc"}]}),
        ),
        (
            "deduped on group",
            json!({"page": 1, "page_size": 100, "dedupe_columns": ["group"]}),
        ),
    ];
    for (case, body) in pages {
        let page = json_of(app, "POST", &format!("{mixed}/query"), Some(body)).await;
        out.insert(format!("page: {case}"), stable(page));
    }
    let small_page = json_of(
        app,
        "POST",
        &format!("{small}/query"),
        Some(json!({"page": 1})),
    )
    .await;
    out.insert("page: Small".into(), stable(small_page));

    let sql = "SELECT \"group\", count(*) AS n, sum(amount) AS total FROM main.\"Mixed\" \
               GROUP BY ALL ORDER BY 1";
    let by_sql = json_of(
        app,
        "POST",
        &format!("/api/nodes/{node}/sql"),
        Some(json!({"sql": sql, "page": 1, "page_size": 100})),
    )
    .await;
    out.insert("sql: grouped totals".into(), stable(by_sql));

    for column in ["id", "name", "amount", "day", "group"] {
        let stats = json_of(app, "GET", &format!("{mixed}/columns/{column}/stats"), None).await;
        out.insert(format!("stats: {column}"), stable(stats));
    }
    let filtered_stats = json_of(
        app,
        "POST",
        &format!("{mixed}/columns/amount/stats"),
        Some(json!({"filters": [{"column": "group", "operator": "=", "value": "east"}]})),
    )
    .await;
    out.insert("stats: amount, east only".into(), stable(filtered_stats));

    let fractions = json_of(
        app,
        "POST",
        &format!("{mixed}/null-fractions"),
        Some(json!({"page": 1, "page_size": 100})),
    )
    .await;
    out.insert("null fractions".into(), stable(fractions));

    let export = json!({"format": "csv", "filename": "mixed", "sheets": [
        {"node_id": node, "name": "Mixed",
         "sql": "SELECT * FROM main.\"Mixed\" ORDER BY id"}
    ]});
    let (status, bytes) = send(app, "POST", "/api/exports", Some(export)).await;
    let csv = String::from_utf8(bytes).unwrap();
    assert_eq!(status, 200, "export: {csv}");
    out.insert("export: csv".into(), Value::String(csv));
    out
}

#[tokio::test(flavor = "multi_thread")]
async fn workbook_node_answers_match_the_copying_node() {
    let root = tempfile::tempdir().unwrap();
    let book = root.path().join("mixed.xlsx");
    write_workbook(&book);
    let state = AppState::load(Dirs {
        data: root.path().join("data"),
        cache: root.path().join("cache"),
    })
    .unwrap();
    register_upload(&state, None, "w", "mixed.xlsx", &book).unwrap();
    let app = quark_core::router(state.clone());
    let (status, body) = send(
        &app,
        "POST",
        "/api/nodes/upload/w/confirm",
        Some(json!({"sheets": ["Mixed", "Small"]})),
    )
    .await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));

    let got = Value::Object(answers(&app, "w").await);

    if std::env::var_os("QUARK_RECORD_GOLDEN").is_some() {
        std::fs::create_dir_all(Path::new(GOLDEN).parent().unwrap()).unwrap();
        std::fs::write(GOLDEN, serde_json::to_string_pretty(&got).unwrap() + "\n").unwrap();
        return;
    }
    let expected: Value = serde_json::from_str(&std::fs::read_to_string(GOLDEN).unwrap()).unwrap();
    for (case, want) in expected.as_object().unwrap() {
        assert_eq!(&got[case], want, "{case}");
    }
    assert_eq!(
        got.as_object().unwrap().len(),
        expected.as_object().unwrap().len()
    );
}

/// Review P3-1 (ledger L131): a `quark:sheet:` comment marks a sheet only while the cache it
/// names is attached in this engine. A user's own view carrying one stays a VIEW, and its sorted
/// page reads the view rather than a rowid it does not have.
#[tokio::test(flavor = "multi_thread")]
async fn a_users_view_with_a_sheet_comment_stays_a_view() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("user.duckdb");
    duckdb::Connection::open(&file)
        .unwrap()
        .execute_batch(
            "CREATE TABLE t AS SELECT * FROM (VALUES (2), (1), (3)) AS v(n); \
             CREATE VIEW v AS SELECT n FROM t; \
             COMMENT ON VIEW v IS 'quark:sheet:\"cache_0123456789abcdef\"';",
        )
        .unwrap();
    let state = AppState::load(Dirs {
        data: root.path().join("data"),
        cache: root.path().join("cache"),
    })
    .unwrap();
    let app = quark_core::router(state);
    let (status, node) = send(
        &app,
        "POST",
        "/api/nodes/attach",
        Some(json!({"path": file.to_string_lossy()})),
    )
    .await;
    assert_eq!(status, 201, "{}", String::from_utf8_lossy(&node));
    let node: Value = serde_json::from_slice(&node).unwrap();
    let node = node["id"].as_str().unwrap();

    let datasets = json_of(&app, "GET", &format!("/api/nodes/{node}/datasets"), None).await;
    let view = datasets
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["name"] == "v")
        .unwrap_or_else(|| panic!("no dataset v in {datasets}"));
    assert_eq!(view["type"], "VIEW", "{datasets}");

    let page = json_of(
        &app,
        "POST",
        &format!(
            "/api/nodes/{node}/datasets/{}/query",
            view["id"].as_str().unwrap()
        ),
        Some(json!({"page": 1, "page_size": 10,
                    "sorts": [{"column": "n", "direction": "desc"}]})),
    )
    .await;
    assert_eq!(
        page["rows"],
        json!([{"n": 3}, {"n": 2}, {"n": 1}]),
        "{page}"
    );
}
