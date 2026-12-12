//! The null-fraction follow-up routes (SPL-22 T4): `POST …/datasets/{dataset}/null-fractions` and
//! `POST …/sql/null-fractions` take the page's body and answer as the page route does.

use super::{app, as_json, post_json, query_uri};
use serde_json::{Value, json};

fn follow_up_uri() -> String {
    query_uri().replace("/query", "/null-fractions")
}

const SQL_PAGE: &str = "/api/nodes/legacy/sql";
const SQL_FOLLOW_UP: &str = "/api/nodes/legacy/sql/null-fractions";

#[tokio::test]
async fn follow_up_routes_return_the_page_columns_and_total() {
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let dataset = json!({"dedupe_columns": ["b"]});
    let mut sql = dataset.clone();
    sql["sql"] = json!("SELECT * FROM data");
    for (page_uri, uri, body) in [
        (query_uri(), follow_up_uri(), dataset),
        (SQL_PAGE.to_owned(), SQL_FOLLOW_UP.to_owned(), sql),
    ] {
        let (status, _, page) = post_json(&app, &page_uri, None, body.clone()).await;
        assert_eq!(status, 200, "{page_uri}");
        let (status, headers, bytes) = post_json(&app, &uri, None, body).await;
        assert_eq!(status, 200, "{uri}: {}", String::from_utf8_lossy(&bytes));
        assert_eq!(headers["content-type"], "application/json");
        let stats = as_json(&bytes);
        assert_eq!(stats["total_rows"], 3, "{uri}");
        assert_eq!(stats["columns"], as_json(&page)["columns"], "{uri}");
    }
}

#[tokio::test]
async fn follow_up_routes_reject_a_bad_request_as_the_page_route_does() {
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let mut cases: Vec<(String, String, Value)> = Vec::new();
    for paging in [
        json!({"page": 0}),
        json!({"page_size": 0}),
        json!({"page_size": 1001}),
        json!({"dedupe_columns": ["missing"]}),
    ] {
        let mut sql = paging.clone();
        sql["sql"] = json!("SELECT 1");
        cases.push((query_uri(), follow_up_uri(), paging));
        cases.push((SQL_PAGE.to_owned(), SQL_FOLLOW_UP.to_owned(), sql));
    }
    for sql in ["DROP VIEW data", "SELECT 1; SELECT 2"] {
        cases.push((
            SQL_PAGE.to_owned(),
            SQL_FOLLOW_UP.to_owned(),
            json!({"sql": sql}),
        ));
    }
    cases.push((
        SQL_PAGE.to_owned(),
        SQL_FOLLOW_UP.to_owned(),
        json!({"query": "SELECT 1"}),
    ));
    for (page_uri, uri, body) in cases {
        let (page_status, _, page) = post_json(&app, &page_uri, None, body.clone()).await;
        assert_eq!(page_status, 422, "{page_uri} {body}");
        let (status, _, bytes) = post_json(&app, &uri, None, body.clone()).await;
        assert_eq!(status, 422, "{uri} {body}");
        assert_eq!(bytes, page, "{uri} {body}");
    }
}

#[tokio::test]
async fn follow_up_routes_report_an_unknown_node_or_dataset() {
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let (status, _, bytes) = post_json(
        &app,
        "/api/nodes/legacy/datasets/bm9wZQ/null-fractions",
        None,
        json!({}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(as_json(&bytes), json!({"detail": "Dataset not found"}));
    let (status, _, bytes) = post_json(
        &app,
        "/api/nodes/nope/sql/null-fractions",
        None,
        json!({"sql": "SELECT 1"}),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(as_json(&bytes), json!({"detail": "Node not found"}));
}
