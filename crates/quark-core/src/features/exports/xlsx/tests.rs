//! Tests for XLSX exports: sheet names and order, text that stays text, typed cells, the cell size limit and empty results.

use std::io::Cursor;

use axum::body::Body;
use axum::http::Response;
use calamine::{Data, Reader, Xlsx};
use chrono::NaiveDate;
use http_body_util::BodyExt;
use rust_xlsxwriter::Format;
use serde_json::{Value, json};

use super::super::tests::{app, export, exports_in, failure, sheet};
use super::{Formats, date_serial, date_time_serial, past_the_limit, sheet_fits};

async fn workbook(response: Response<Body>) -> Xlsx<Cursor<Vec<u8>>> {
    assert_eq!(response.status(), 200);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    Xlsx::new(Cursor::new(bytes.to_vec())).unwrap()
}

fn xlsx_request(sheets: &[Value]) -> Value {
    json!({"format": "xlsx", "sheets": sheets})
}

fn named(name: &str, sql: &str) -> Value {
    json!({"node_id": "legacy", "name": name, "sql": sql})
}

fn rows(book: &mut Xlsx<Cursor<Vec<u8>>>, name: &str) -> Vec<Vec<Data>> {
    let range = book.worksheet_range(name).unwrap();
    range.rows().map(<[Data]>::to_vec).collect()
}

#[tokio::test]
async fn sheets_follow_request_order_and_names() {
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let request = xlsx_request(&[
        named("Totals", "SELECT count(*) AS n FROM data"),
        named("Bad/Name*", "SELECT b FROM data WHERE a < 2 ORDER BY a"),
        named("bad_name_", "SELECT 7 AS seven"),
    ]);

    let mut book = workbook(export(&app, request).await).await;

    assert_eq!(book.sheet_names(), ["Totals", "Bad_Name_", "bad_name_ (2)"]);
    assert_eq!(rows(&mut book, "Totals")[1], [Data::Float(6000.0)]);
    let second = rows(&mut book, "Bad_Name_");
    assert_eq!(second[0], [Data::String("b".to_owned())]);
    assert_eq!(second[2], [Data::String("value-1".to_owned())]);
    assert_eq!(rows(&mut book, "bad_name_ (2)")[1], [Data::Float(7.0)]);
    assert!(exports_in(root.path()).is_empty());
}

#[tokio::test]
async fn text_is_never_a_formula() {
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let sql = "SELECT * FROM (VALUES ('=1+1', '@SUM(1,1)', '#N/A')) v(a, b, c)";

    let mut book = workbook(export(&app, xlsx_request(&[named("Edge", sql)])).await).await;

    let expected = ["=1+1", "@SUM(1,1)", "#N/A"].map(|text| Data::String(text.to_owned()));
    assert_eq!(rows(&mut book, "Edge")[1], expected);
    let formulas = book.worksheet_formula("Edge").unwrap();
    assert!(formulas.rows().flatten().all(String::is_empty));
}

#[tokio::test]
async fn typed_cells_keep_numbers_dates_durations_and_empty_cells() {
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let sql = "SELECT 3 AS i, 1.5 AS f, 12.34::DECIMAL(10,2) AS d, true AS b, NULL AS n, \
               DATE '2026-09-01' AS day, TIMESTAMP '2026-09-01 12:30:45' AS moment, \
               INTERVAL '1 day 2 hours' AS span";

    let mut book = workbook(export(&app, xlsx_request(&[named("Types", sql)])).await).await;

    let row = &rows(&mut book, "Types")[1];
    assert_eq!(
        row[..4],
        [
            Data::Float(3.0),
            Data::Float(1.5),
            Data::Float(12.34),
            Data::Bool(true)
        ]
    );
    assert_eq!(row[4], Data::Empty);
    let serial = |data: &Data| match data {
        Data::DateTime(value) => (value.as_f64(), value.is_duration()),
        other => panic!("not a date cell: {other:?}"),
    };
    assert_eq!(serial(&row[5]), (46266.0, false));
    let (moment, is_duration) = serial(&row[6]);
    assert!((moment - 46_266.521_354_166_67).abs() < 1e-9 && !is_duration);
    assert_eq!(serial(&row[7]), (26.0 / 24.0, true));
}

#[test]
fn duration_cells_use_the_openpyxl_timedelta_format() {
    // `openpyxl.styles.numbers.FORMAT_DATE_TIMEDELTA` is "[hh]:mm:ss". calamine reads "[h]:mm:ss"
    // and "[hh]:mm:ss" alike as a duration, so the string is pinned on the format the writer applies.
    assert_eq!(
        Formats::new().duration,
        Format::new().set_num_format("[hh]:mm:ss")
    );
}

#[tokio::test]
async fn too_many_rows_is_422_and_leaves_no_file() {
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let sql = "SELECT 1 AS one FROM range(1048576)";

    let failed = export(&app, xlsx_request(&[named("Big", sql)])).await;

    assert_eq!(
        failure(failed).await,
        (
            422,
            "XLSX holds at most 1,048,575 rows per sheet; \
             filter the View or export it as CSV, Parquet or JSON"
                .to_owned()
        )
    );
    assert!(exports_in(root.path()).is_empty());
}

#[tokio::test]
async fn oversized_text_is_422_and_leaves_no_file() {
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let long = |count: usize| named("Long", &format!("SELECT repeat('x', {count}) AS value"));

    let failed = export(&app, xlsx_request(&[long(32_768)])).await;

    assert_eq!(
        failure(failed).await,
        (422, "Excel cell text exceeds 32767 characters".to_owned())
    );
    assert!(exports_in(root.path()).is_empty());
    let mut book = workbook(export(&app, xlsx_request(&[long(32_767)])).await).await;
    assert_eq!(
        rows(&mut book, "Long")[1][0],
        Data::String("x".repeat(32_767))
    );
}

#[tokio::test]
async fn empty_results_export_valid_files() {
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let request = xlsx_request(&[sheet("legacy", "SELECT a, b FROM data WHERE false")]);

    let mut book = workbook(export(&app, request).await).await;

    let expected = ["a", "b"].map(|name| Data::String(name.to_owned()));
    assert_eq!(rows(&mut book, "Sheet"), [expected]);
}

#[test]
fn dates_before_march_1900_follow_openpyxl_serials() {
    let date = |year, month, day| NaiveDate::from_ymd_opt(year, month, day).unwrap();

    assert_eq!(date_serial(date(1899, 12, 31)), 0.0);
    assert_eq!(date_serial(date(1900, 1, 1)), 1.0);
    assert_eq!(date_serial(date(1900, 2, 28)), 59.0);
    assert_eq!(date_serial(date(1900, 3, 1)), 61.0);
    let noon = date(1900, 1, 1).and_hms_opt(12, 0, 0).unwrap();
    assert_eq!(date_time_serial(noon), 1.5);
}

#[test]
fn sheet_fits_holds_at_the_excel_limit_and_not_past_it() {
    assert!(sheet_fits(0));
    assert!(sheet_fits(1_048_575));
    assert!(!sheet_fits(1_048_576));
}

#[test]
fn the_streaming_backstop_accepts_the_last_excel_row_and_rejects_the_next() {
    // Row 0 is the header, so zero-based row 1_048_575 is the last data row Excel holds.
    assert!(!past_the_limit(1));
    assert!(!past_the_limit(1_048_575));
    assert!(past_the_limit(1_048_576));
}

#[tokio::test]
async fn rows_are_counted_before_any_cell_is_written() {
    // The first cell is oversized. A count-first export reports the row limit; a streaming one
    // would hit the text error on row one.
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let sql =
        "SELECT CASE WHEN i = 0 THEN repeat('x', 40000) ELSE 'a' END AS v FROM range(1048576) t(i)";

    let failed = export(&app, xlsx_request(&[named("Big", sql)])).await;

    let (status, detail) = failure(failed).await;
    assert_eq!(status, 422);
    assert!(
        detail.starts_with("XLSX holds at most 1,048,575 rows per sheet"),
        "{detail}"
    );
    assert!(exports_in(root.path()).is_empty());
}

#[tokio::test]
async fn all_sheet_rows_are_counted_before_the_first_sheet_is_written() {
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let failed = export(
        &app,
        xlsx_request(&[
            named("First", "SELECT repeat('x', 40000) AS v"),
            named("Big", "SELECT 1 AS v FROM range(1048576)"),
        ]),
    )
    .await;

    let (status, detail) = failure(failed).await;
    assert_eq!(status, 422);
    assert!(
        detail.starts_with("XLSX holds at most 1,048,575 rows per sheet"),
        "{detail}"
    );
    assert!(exports_in(root.path()).is_empty());
}

/// The compressed size of `xml` deflated by the `zip` crate the writer uses, at `level`.
fn deflated_size(xml: &[u8], level: i64) -> u64 {
    use std::io::Write;
    use zip::write::{SimpleFileOptions, ZipWriter};
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(level));
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.start_file("sheet.xml", options).unwrap();
    writer.write_all(xml).unwrap();
    let mut archive = zip::ZipArchive::new(writer.finish().unwrap()).unwrap();
    archive.by_index(0).unwrap().compressed_size()
}

#[tokio::test]
async fn sheets_are_deflated_at_zip_level_3() {
    // SPL-24 T4 (L105 Q4): Excel's own level. zip 9.9.0 sets no deflate-option flag bits, so the
    // level is read from the size: the sheet's XML, re-deflated by the same `zip` and flate2 build
    // at levels 3 and 6, gives two references about 11 % apart on this fixture. The writer streams
    // the XML in its own chunks, which moves its output a few hundred bytes (under 0.1 %) from a
    // one-shot deflate, so the check is within 2 % of level 3: deterministic, and far from level 6.
    let root = tempfile::tempdir().unwrap();
    let app = app(root.path());
    let sql = "SELECT a, b, a * 7 % 1000 AS c, 'note ' || (a % 50) AS d FROM data, range(4)";
    let response = export(&app, xlsx_request(&[named("Data", sql)])).await;
    assert_eq!(response.status(), 200);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();

    let mut archive = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    let mut entry = archive.by_name("xl/worksheets/sheet1.xml").unwrap();
    assert_eq!(entry.compression(), zip::CompressionMethod::Deflated);
    let exported = entry.compressed_size();
    let mut xml = Vec::new();
    std::io::Read::read_to_end(&mut entry, &mut xml).unwrap();

    let (level_3, level_6) = (deflated_size(&xml, 3), deflated_size(&xml, 6));
    assert!(
        level_3 > level_6 * 105 / 100,
        "the fixture must tell level 3 from 6"
    );
    assert!(
        exported.abs_diff(level_3) * 50 <= level_3,
        "sheet1.xml is {exported} bytes deflated; level 3 gives {level_3}, level 6 {level_6}"
    );
}
