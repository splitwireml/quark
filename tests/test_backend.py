import base64
import csv
import datetime as dt
import io
import json
import os
import stat
import sys
import threading
import time
import zipfile
from concurrent.futures import ThreadPoolExecutor
from decimal import Decimal
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).parent.parent))

import duckdb
import pytest

import backend.app as backend_app
from backend.app import page_count, safe, sheet_fits
from backend_client import make_client


@pytest.fixture
def client(tmp_path):
    with make_client(tmp_path) as client:
        yield client


def upload(client, name, content):
    response = client.post("/api/nodes/upload", files={"file": (name, content)})
    assert response.status_code == 201, response.text
    return response.json()


def dataset(client, node, name, schema="main"):
    datasets = client.get(f"/api/nodes/{node['id']}/datasets").json()
    return next(item for item in datasets if (item["schema"], item["name"]) == (schema, name))


def join_payload(left_node, left_dataset, right_node, right_dataset, left_keys, right_keys):
    return {
        "left": {"node_id": left_node["id"], "dataset": left_dataset["id"]},
        "right": {"node_id": right_node["id"], "dataset": right_dataset["id"]},
        "left_keys": left_keys,
        "right_keys": right_keys,
    }


def export_sheet(node, name, sql):
    return {"node_id": node["id"], "name": name, "sql": sql}


def test_export_csv_returns_every_row_with_headers_and_safe_filename(client, tmp_path):
    content = b"value\n" + b"".join(f"{value}\n".encode() for value in range(1205))
    node = upload(client, "numbers.csv", content)

    response = client.post("/api/exports", json={
        "format": "csv",
        "filename": "../../all-data",
        "sheets": [export_sheet(node, "Numbers", "SELECT * FROM numbers ORDER BY value")],
    })

    assert response.status_code == 200, response.text
    assert response.headers["content-type"].startswith("text/csv")
    assert 'filename="all-data.csv"' in response.headers["content-disposition"]
    assert list(csv.reader(io.StringIO(response.text))) == [
        ["value"], *[[str(value)] for value in range(1205)],
    ]
    assert list(tmp_path.glob("*.csv")) == []


def test_export_xlsx_writes_multiple_nodes_and_stream_safe_values(client, tmp_path):
    people = upload(client, "people.csv", b"id,name\n1,Ada\n2,Bob\n")
    db = tmp_path / "metrics.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE TABLE metrics(day DATE, amount DECIMAL(10,2), nested INTEGER[], raw BLOB, note VARCHAR)")
        con.execute(
            "INSERT INTO metrics VALUES (?, ?, ?, ?, ?)",
            [dt.date(2026, 9, 1), "12.34", [1, 2], b"\x00\xff", "a\x01b"],
        )
    metrics = client.post("/api/nodes/attach", json={"path": str(db)}).json()

    response = client.post("/api/exports", json={
        "format": "xlsx",
        "filename": "../report.csv",
        "sheets": [
            export_sheet(people, "People", "SELECT * FROM people ORDER BY id"),
            export_sheet(metrics, "Metrics", "SELECT * FROM metrics"),
        ],
    })

    assert response.status_code == 200, response.text
    assert response.headers["content-type"] == "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
    assert 'filename="report.xlsx"' in response.headers["content-disposition"]
    from openpyxl import load_workbook
    workbook = load_workbook(io.BytesIO(response.content), read_only=True, data_only=True)
    assert workbook.sheetnames == ["People", "Metrics"]
    assert list(workbook["People"].values) == [("id", "name"), (1, "Ada"), (2, "Bob")]
    header, values = list(workbook["Metrics"].values)
    assert header == ("day", "amount", "nested", "raw", "note")
    day, amount, nested, raw, note = values
    assert (day.date() if isinstance(day, dt.datetime) else day) == dt.date(2026, 9, 1)
    assert amount == 12.34
    assert (nested, raw, note) == ("[1, 2]", "00ff", "ab")
    workbook.close()
    assert list(tmp_path.glob("*.xlsx")) == []


def test_export_xlsx_sanitizes_and_uniquifies_sheet_names_case_insensitively(client):
    node = upload(client, "items.csv", b"value\n1\n")
    sql = "SELECT * FROM items"
    response = client.post("/api/exports", json={
        "format": "xlsx",
        "sheets": [
            export_sheet(node, "Bad/Name*", sql),
            export_sheet(node, "bad_name_", sql),
            export_sheet(node, "   ", sql),
            export_sheet(node, "x" * 40, sql),
            export_sheet(node, "a" * 30 + "'x", sql),
            export_sheet(node, "a" * 26 + "'bcde", sql),
            export_sheet(node, "a" * 26 + "'bcde", sql),
            export_sheet(node, "History", sql),
            export_sheet(node, "history", sql),
        ],
    })

    assert response.status_code == 200, response.text
    from openpyxl import load_workbook
    workbook = load_workbook(io.BytesIO(response.content), read_only=True)
    assert workbook.sheetnames == [
        "Bad_Name_", "bad_name_ (2)", "Sheet", "x" * 31,
        "a" * 30, "a" * 26 + "'bcde", "a" * 26 + " (2)",
        "History_", "history_ (2)",
    ]
    workbook.close()


def test_export_xlsx_preserves_excel_unsafe_scalars_headers_and_zoned_dates(client, tmp_path):
    db = tmp_path / "edge-values.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("""
            CREATE TABLE edge_values(
              exact DECIMAL(38,18), special DOUBLE, zoned TIMESTAMPTZ,
              formula_text VARCHAR, error_text VARCHAR, invalid_xml VARCHAR, exact_int HUGEINT,
              nested DECIMAL(38,18)[]
            )
        """)
        con.executemany(
            "INSERT INTO edge_values VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            [
                ("123456789012345678.123456789012345678", float("nan"), "2026-09-01 12:00:00+04", "=1+1", "#N/A", "bad\ufffevalue", 1000000000000001, [Decimal("123456789012345678.123456789012345678")]),
                ("123456789012345678.123456789012345678", float("inf"), "2026-09-01 12:00:00+04", "=2+2", "#REF!", "clean", 999999999999999, [Decimal("123456789012345678.123456789012345678")]),
            ],
        )
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()

    response = client.post("/api/exports", json={
        "format": "xlsx",
        "sheets": [export_sheet(node, "'Edges'", 'SELECT *, 1 AS "bad\u0001header", invalid_xml AS "bad\ufffeheader" FROM edge_values')],
    })

    assert response.status_code == 200, response.text
    from openpyxl import load_workbook
    workbook = load_workbook(io.BytesIO(response.content), read_only=True, data_only=True)
    assert workbook.sheetnames == ["Edges"]
    header, first, second = list(workbook["Edges"].values)
    zoned = dt.datetime(2026, 9, 1, 8, 0, tzinfo=dt.timezone.utc).astimezone().isoformat()
    assert header == ("exact", "special", "zoned", "formula_text", "error_text", "invalid_xml", "exact_int", "nested", "badheader", "badheader")
    assert first == (
        "123456789012345678.123456789012345678", "NaN", zoned,
        "=1+1", "#N/A", "badvalue", "1000000000000001",
        '["123456789012345678.123456789012345678"]', 1, "badvalue",
    )
    assert second == (
        "123456789012345678.123456789012345678", "Infinity", zoned,
        "=2+2", "#REF!", "clean", 999999999999999,
        '["123456789012345678.123456789012345678"]', 1, "clean",
    )
    workbook.close()


@pytest.mark.python_only
def test_export_and_metadata_are_serialized(tmp_path, monkeypatch):
    original_connect = duckdb.connect
    executing = threading.Lock()
    export_started = threading.Event()
    metadata_started = threading.Event()
    overlap = threading.Event()
    release = threading.Event()

    class CoordinatedConnection:
        def __init__(self, con):
            self.con = con

        def __getattr__(self, name):
            return getattr(self.con, name)

        def execute(self, sql, *args, **kwargs):
            if not export_started.is_set() and "range(5001)" not in str(sql):
                return self.con.execute(sql, *args, **kwargs)
            if not executing.acquire(blocking=False):
                overlap.set()
                release.wait(2)
                raise RuntimeError("shared DuckDB connection used concurrently")
            try:
                if "range(5001)" in str(sql):
                    export_started.set()
                    assert release.wait(3)
                return self.con.execute(sql, *args, **kwargs)
            finally:
                executing.release()

    monkeypatch.setattr(
        backend_app.duckdb,
        "connect",
        lambda *args, **kwargs: CoordinatedConnection(original_connect(*args, **kwargs)),
    )
    with make_client(tmp_path, raise_server_exceptions=False) as client:
        node = upload(client, "items.csv", b"value\n1\n")
        payload = {
            "format": "csv",
            "sheets": [export_sheet(node, "Rows", "SELECT i FROM range(5001) t(i)")],
        }

        def get_metadata():
            metadata_started.set()
            return client.get(f"/api/nodes/{node['id']}/datasets")

        with ThreadPoolExecutor(max_workers=2) as executor:
            export_future = executor.submit(client.post, "/api/exports", json=payload)
            assert export_started.wait(2)
            metadata_future = executor.submit(get_metadata)
            assert metadata_started.wait(2)
            try:
                overlap.wait(1)
            finally:
                release.set()
            export_response = export_future.result(timeout=5)
            metadata_response = metadata_future.result(timeout=5)

    assert not overlap.is_set()
    assert export_response.status_code == metadata_response.status_code == 200
    assert len(export_response.text.splitlines()) == 5002
    assert metadata_response.json()[0]["name"] == "items"


def test_export_csv_neutralizes_spreadsheet_formulas(client, tmp_path):
    db = tmp_path / "formula-text.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE TABLE formula_text(value VARCHAR)")
        con.executemany("INSERT INTO formula_text VALUES (?)", [("=1+1",), ("+1",), ("-1",), ("@SUM(1,1)",), ("plain",)])
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()

    response = client.post("/api/exports", json={
        "format": "csv", "sheets": [export_sheet(node, "Values", "SELECT * FROM formula_text")],
    })

    assert response.status_code == 200, response.text
    assert list(csv.reader(io.StringIO(response.text))) == [
        ["value"], ["'=1+1"], ["'+1"], ["'-1"], ["'@SUM(1,1)"], ["plain"],
    ]


def test_xlsx_rejects_oversized_cells_without_truncating_csv(client, tmp_path):
    from openpyxl.worksheet._writer import ALL_TEMP_FILES

    node = upload(client, "items.csv", b"value\n1\n")
    sheet = export_sheet(node, "Long", "SELECT repeat('x', 40000) AS value")
    existing_openpyxl_files = set(ALL_TEMP_FILES)

    xlsx = client.post("/api/exports", json={"format": "xlsx", "sheets": [sheet]})
    csv_response = client.post("/api/exports", json={"format": "csv", "sheets": [sheet]})

    assert xlsx.status_code == 422
    assert "exceeds 32767" in xlsx.json()["detail"]
    assert len(list(csv.reader(io.StringIO(csv_response.text)))[1][0]) == 40000
    assert not list(tmp_path.rglob(".export-*"))
    assert set(ALL_TEMP_FILES) == existing_openpyxl_files


def test_sheet_fits_holds_at_the_excel_limit_and_not_past_it():
    assert sheet_fits(0)
    assert sheet_fits(1_048_575)
    assert not sheet_fits(1_048_576)


def test_xlsx_over_the_row_limit_is_422_fast_and_leaves_no_file(client, tmp_path):
    node = upload(client, "items.csv", b"value\n1\n")
    # The first cell is oversized: a count-first export reports the row limit, a streaming one the text error.
    sql = "SELECT CASE WHEN i = 0 THEN repeat('x', 40000) ELSE 'a' END AS v FROM range(1048576) t(i)"
    started = time.monotonic()

    response = client.post("/api/exports", json={"format": "xlsx", "sheets": [export_sheet(node, "Big", sql)]})

    assert time.monotonic() - started < 10
    assert response.status_code == 422
    assert response.json()["detail"] == (
        "XLSX holds at most 1,048,575 rows per sheet; filter the View or export it as CSV, Parquet or JSON"
    )
    assert not list(tmp_path.rglob(".export-*"))


def test_export_rejects_non_read_only_unknown_and_external_sql(client, tmp_path):
    node = upload(client, "items.csv", b"value\n1\n")
    secret = tmp_path / "secret.txt"
    secret.write_text("private")
    for sql in (
        "DELETE FROM items",
        "SELECT 1; SELECT 2",
        "SELECT * FROM missing_table",
        f"SELECT content FROM read_text('{secret}')",
    ):
        response = client.post("/api/exports", json={
            "format": "xlsx", "sheets": [export_sheet(node, "Items", sql)],
        })
        assert response.status_code == 422, response.text
    assert client.post("/api/exports", json={
        "format": "csv",
        "sheets": [{"node_id": "missing", "name": "Items", "sql": "SELECT 1"}],
    }).status_code == 404
    assert list(tmp_path.glob("*.xlsx")) == []


def test_export_parquet_writes_typed_columns(client, tmp_path):
    node = upload(client, "people.csv", b"id,name\n1,Ada\n2,Bob\n")

    response = client.post("/api/exports", json={
        "format": "parquet",
        "filename": "../people",
        "sheets": [export_sheet(node, "People", "SELECT * FROM people ORDER BY id")],
    })

    assert response.status_code == 200, response.text
    assert response.headers["content-type"] == "application/vnd.apache.parquet"
    assert 'filename="people.parquet"' in response.headers["content-disposition"]
    written = tmp_path / "written.parquet"
    written.write_bytes(response.content)
    with duckdb.connect() as con:
        assert con.execute(f"SELECT id, name FROM read_parquet('{written}') ORDER BY id").fetchall() == [(1, "Ada"), (2, "Bob")]
    assert list(tmp_path.glob(".export-*")) == []


def test_export_json_row_objects_and_column_lists(client, tmp_path):
    node = upload(client, "people.csv", b"id,name\n1,Ada\n2,Bob\n")
    sheet = export_sheet(node, "People", "SELECT * FROM people ORDER BY id")

    rows = client.post("/api/exports", json={"format": "json", "filename": "people", "sheets": [sheet]})
    assert rows.status_code == 200, rows.text
    assert rows.headers["content-type"] == "application/json"
    assert 'filename="people.json"' in rows.headers["content-disposition"]
    assert json.loads(rows.text) == [{"id": 1, "name": "Ada"}, {"id": 2, "name": "Bob"}]

    columns = client.post("/api/exports", json={
        "format": "json", "json_layout": "columns", "sheets": [sheet],
    })
    assert columns.status_code == 200, columns.text
    assert json.loads(columns.text) == {"id": [1, 2], "name": ["Ada", "Bob"]}

    duplicated = client.post("/api/exports", json={
        "format": "json",
        "json_layout": "columns",
        "sheets": [export_sheet(node, "People", "SELECT id, id FROM people")],
    })
    assert duplicated.status_code == 422
    assert "unique column names" in duplicated.json()["detail"]
    assert list(tmp_path.glob(".export-*")) == []


def test_export_csv_requires_exactly_one_sheet_and_payload_bounds(client):
    node = upload(client, "items.csv", b"value\n1\n")
    sheet = export_sheet(node, "Items", "SELECT * FROM items")
    for single in ("csv", "parquet", "json"):
        for sheets in ([], [sheet, sheet]):
            assert client.post("/api/exports", json={"format": single, "sheets": sheets}).status_code == 422
    assert client.post("/api/exports", json={
        "format": "xlsx", "sheets": [sheet] * 101,
    }).status_code == 422


@pytest.mark.skeleton
def test_upload_list_datasets_delete_and_registry_restart(tmp_path):
    with make_client(tmp_path) as client:
        node = upload(client, "people.csv", b"name,age\nAda,37\nBob,\n")
        assert node["name"] == "people.csv"
        assert node["kind"] == "upload"
        assert client.get("/api/nodes").json() == [node]
        datasets = client.get(f"/api/nodes/{node['id']}/datasets").json()
        assert datasets == [{
            "id": datasets[0]["id"], "name": "people", "schema": "main", "type": "VIEW",
            "columns": ["name", "age"],
        }]

    registry = json.loads((tmp_path / "registry.json").read_text())
    assert registry == [{**node, "dataset_name": "people"}]
    with make_client(tmp_path) as restarted:
        assert restarted.get("/api/nodes").json() == [node]
        assert restarted.delete(f"/api/nodes/{node['id']}").status_code == 204
        assert restarted.get("/api/nodes").json() == []
    assert Path(node["source"]).exists() is False


@pytest.mark.skeleton
def test_flat_file_aliases_are_safe_and_persist_across_restart(tmp_path):
    cases = [
        ("Claims v1.csv", "claims_v1"),
        ("sales---Q2!!!.csv", "sales_q2"),
        ("123.csv", "data_123"),
        ("!!!.csv", "data"),
        ("Mixed.Case Name.csv", "mixed_case_name"),
    ]
    uploaded = []
    with make_client(tmp_path) as client:
        for filename, alias in cases:
            node = upload(client, filename, b"value\n1\n")
            uploaded.append((node, alias))
            assert [item["name"] for item in client.get(f"/api/nodes/{node['id']}/datasets").json()] == [alias]
            response = client.post(f"/api/nodes/{node['id']}/sql", json={"sql": f"SELECT * FROM {alias}"})
            assert response.status_code == 200, response.text
            assert response.json()["rows"] == [{"value": 1}]

    registry = json.loads((tmp_path / "registry.json").read_text())
    assert [node["dataset_name"] for node in registry] == [alias for _, alias in uploaded]
    with make_client(tmp_path) as restarted:
        for node, alias in uploaded:
            assert [item["name"] for item in restarted.get(f"/api/nodes/{node['id']}/datasets").json()] == [alias]
            response = restarted.post(f"/api/nodes/{node['id']}/sql", json={"sql": f"SELECT * FROM {alias}"})
            assert response.status_code == 200, response.text
            assert response.json()["rows"] == [{"value": 1}]


@pytest.mark.skeleton
def test_legacy_registry_without_dataset_name_keeps_data_view(tmp_path):
    source = tmp_path / "uploads" / "legacy.csv"
    source.parent.mkdir()
    source.write_bytes(b"value\n1\n")
    node = {"id": "legacy", "name": "Claims v1.csv", "kind": "upload", "source": str(source)}
    (tmp_path / "registry.json").write_text(json.dumps([node]))

    with make_client(tmp_path) as client:
        assert [item["name"] for item in client.get("/api/nodes/legacy/datasets").json()] == ["data"]
        response = client.post("/api/nodes/legacy/sql", json={"sql": "SELECT * FROM data"})
        assert response.status_code == 200, response.text
        assert response.json()["rows"] == [{"value": 1}]
    assert json.loads((tmp_path / "registry.json").read_text()) == [node]


@pytest.mark.skeleton
def test_restart_keeps_registry_entries_when_a_source_is_temporarily_missing(tmp_path):
    node = {"id": "offline", "name": "offline.csv", "kind": "upload", "source": str(tmp_path / "uploads" / "offline.csv")}
    (tmp_path / "uploads").mkdir()
    (tmp_path / "registry.json").write_text(json.dumps([node]))

    with make_client(tmp_path) as client:
        assert client.get("/api/nodes").json() == []
        uploaded = upload(client, "new.csv", b"value\n1\n")
        assert json.loads((tmp_path / "registry.json").read_text()) == [node, {**uploaded, "dataset_name": "new"}]
        assert client.delete(f"/api/nodes/{uploaded['id']}").status_code == 204

    assert json.loads((tmp_path / "registry.json").read_text()) == [node]


@pytest.mark.skeleton
def test_upload_supported_formats_and_rejects_unsupported(client, tmp_path):
    parquet = tmp_path / "x.parquet"
    db = tmp_path / "x.duckdb"
    with duckdb.connect() as con:
        con.execute("COPY (SELECT 1 AS n) TO ? (FORMAT PARQUET)", [str(parquet)])
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE TABLE items AS SELECT 1 AS n")

    cases = {
        "x.csv": b"n\n1\n",
        "x.tsv": b"n\n1\n",
        "x.json": b'[{"n":1}]',
        "x.ndjson": b'{"n":1}\n',
        "x.jsonl": b'{"n":1}\n',
        "x.parquet": parquet.read_bytes(),
        "x.duckdb": db.read_bytes(),
        "x.db": db.read_bytes(),
    }
    for name, content in cases.items():
        node = upload(client, name, content)
        names = [dataset["name"] for dataset in client.get(f"/api/nodes/{node['id']}/datasets").json()]
        assert names == (["items"] if name.endswith((".duckdb", ".db")) else ["x"])

    response = client.post("/api/nodes/upload", files={"file": ("x.txt", b"no")})
    assert response.status_code == 400


# ponytail: fixture-only workbook edit; use DuckDB append mode when available.
def add_workbook_sheet(workbook, name):
    with zipfile.ZipFile(workbook) as source:
        files = {item.filename: source.read(item) for item in source.infolist()}
    files["xl/workbook.xml"] = files["xl/workbook.xml"].replace(
        b"</sheets>", f'<sheet name="{name}" sheetId="2" r:id="rId99"/></sheets>'.encode()
    )
    files["xl/_rels/workbook.xml.rels"] = files["xl/_rels/workbook.xml.rels"].replace(
        b"</Relationships>", b'<Relationship Id="rId99" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>'
    )
    files["[Content_Types].xml"] = files["[Content_Types].xml"].replace(
        b"</Types>", b'<Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>'
    )
    files["xl/worksheets/sheet2.xml"] = files["xl/worksheets/sheet1.xml"].replace(b">1<", b">2<")
    with zipfile.ZipFile(workbook, "w") as destination:
        for filename, content in files.items():
            destination.writestr(filename, content)


def workbook_preview(client, tmp_path):
    workbook = tmp_path / "sheets.xlsx"
    with duckdb.connect() as con:
        con.execute("INSTALL excel; LOAD excel")
        con.execute("COPY (SELECT 1 AS value) TO ? (FORMAT xlsx, SHEET 'People')", [str(workbook)])
    # ponytail: fixture-only ZIP/XML edit until DuckDB writes multiple worksheets itself.
    add_workbook_sheet(workbook, "O'Reilly")
    return upload(client, "sheets.xlsx", workbook.read_bytes())


def test_upload_workbook_requires_sheet_confirmation(client, tmp_path):
    preview = workbook_preview(client, tmp_path)
    assert preview == {"id": preview["id"], "name": "sheets.xlsx", "kind": "workbook", "sheets": ["People", "O'Reilly"]}
    assert client.get("/api/nodes").json() == []

    node = client.post(f"/api/nodes/upload/{preview['id']}/confirm", json={"sheets": ["O'Reilly"]})
    assert node.status_code == 200, node.text
    node = node.json()
    assert node["kind"] == "upload"
    sheets = client.get(f"/api/nodes/{node['id']}/datasets").json()
    assert [sheet["name"] for sheet in sheets] == ["O'Reilly"]
    response = client.post(f"/api/nodes/{node['id']}/datasets/{sheets[0]['id']}/query", json={})
    assert response.status_code == 200, response.text
    assert response.json()["rows"] == [{"A1": 2.0}]
    assert json.loads((tmp_path / "registry.json").read_text()) == [{**node, "sheets": ["O'Reilly"]}]


def test_workbook_dates_are_typed_summarized_by_year_and_identifiers_stay_text(client, tmp_path):
    workbook = tmp_path / "dates.xlsx"
    with duckdb.connect() as con:
        con.execute("INSTALL excel; LOAD excel")
        con.execute("""
            COPY (SELECT * FROM (VALUES
                ('keep', DATE '2024-01-02', TIMESTAMP '2024-01-02 09:30:00', '2024-001A'),
                ('keep', DATE '2024-02-03', TIMESTAMP '2024-02-03 10:30:00', '2024-002A'),
                ('also', DATE '2025-01-01', TIMESTAMP '2025-01-01 11:30:00', '2025-001A'),
                ('filtered', NULL, NULL, '2025-002A')
            ) t(group_name, day, moment, identifier)) TO ? (FORMAT xlsx, HEADER true, SHEET 'Dates')
        """, [str(workbook)])
    preview = upload(client, "dates.xlsx", workbook.read_bytes())
    node = client.post(f"/api/nodes/upload/{preview['id']}/confirm", json={"sheets": ["Dates"]}).json()
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'Dates')['id']}"

    query = client.post(base + "/query", json={})
    assert query.status_code == 200, query.text
    kinds = {column["name"]: column["profile_kind"] for column in query.json()["columns"]}
    assert kinds == {"group_name": "categorical", "day": "date", "moment": "date", "identifier": "categorical"}
    assert query.json()["rows"][0]["moment"] == "2024-01-02T09:30:00"
    stats = client.post(base + "/columns/day/stats", json={
        "filters": [{"column": "group_name", "operator": "in", "value": ["keep", "also"]}],
        "dedupe_columns": ["group_name"],
    })
    assert stats.status_code == 200, stats.text
    assert (stats.json()["min"], stats.json()["max"]) == ("2024-01-02", "2025-01-01")
    assert stats.json()["year_counts"] == [{"year": "2024", "count": 1}, {"year": "2025", "count": 1}]


def test_workbook_scroll_pages_do_not_reopen_upload(client, tmp_path):
    workbook = tmp_path / "scroll.xlsx"
    with duckdb.connect() as con:
        con.execute("LOAD excel")
        con.execute("COPY (SELECT i AS id FROM range(1000) t(i)) TO ? (FORMAT xlsx, HEADER true, SHEET 'Rows')", [str(workbook)])
    preview = upload(client, "scroll.xlsx", workbook.read_bytes())
    node = client.post(f"/api/nodes/upload/{preview['id']}/confirm", json={"sheets": ["Rows"]}).json()
    view = next(view for view in client.get('/api/projects/default/views').json() if view['source_id'] == node['id'])
    # Removing this test upload makes any accidental Excel rescan fail deterministically.
    # Uploads are sealed read-only (SEC-5); Windows os.unlink refuses read-only files.
    os.chmod(node['source'], stat.S_IWRITE)
    Path(node['source']).unlink()
    for node_id, sql in [(node['id'], 'SELECT * FROM "Rows"'), (view['node_id'], view['sql'])]:
        response = client.post(f"/api/nodes/{node_id}/sql", json={
            "sql": sql, "page": 3, "page_size": 100,
            "sorts": [{"column": "id", "direction": "asc"}],
        })
        assert response.status_code == 200, response.text
        body = response.json()
        assert body['total_rows'] == 1000
        assert body['rows'][0] == {'id': 200}
        assert body['rows'][-1] == {'id': 299}
        assert body['columns'][0]['null_fraction'] == 0


def test_workbook_confirmation_validates_selection_and_cancel(client, tmp_path):
    preview = workbook_preview(client, tmp_path)
    confirm = f"/api/nodes/upload/{preview['id']}/confirm"
    for sheets in ([], ["People", "People"], ["missing"]):
        assert client.post(confirm, json={"sheets": sheets}).status_code == 422
    assert client.delete(f"/api/nodes/upload/{preview['id']}").status_code == 204
    assert client.post(confirm, json={"sheets": ["People"]}).status_code == 404
    assert client.delete(f"/api/nodes/upload/{preview['id']}").status_code == 404


def test_restart_discards_unconfirmed_workbook_upload(tmp_path):
    with make_client(tmp_path) as client:
        preview = workbook_preview(client, tmp_path)
        source = tmp_path / "uploads" / f"{preview['id']}.xlsx"
        assert source.exists()

    with make_client(tmp_path) as restarted:
        assert restarted.post(f"/api/nodes/upload/{preview['id']}/confirm", json={"sheets": ["People"]}).status_code == 404
    assert source.exists() is False


@pytest.mark.rust_only
def test_unreadable_workbook_upload_is_400(client, tmp_path):
    response = client.post("/api/nodes/upload", files={"file": ("broken.xlsx", b"not a zip")})
    assert response.status_code == 400
    assert response.json()["detail"].startswith("Could not open source: ")
    assert list((tmp_path / "uploads").iterdir()) == []


def test_attach_is_read_only_and_missing_paths_fail(client, tmp_path):
    db = tmp_path / "existing.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE TABLE numbers AS SELECT 1 AS n")
    response = client.post("/api/nodes/attach", json={"path": str(db)})
    assert response.status_code == 201
    node = response.json()
    assert node["kind"] == "attached"
    datasets = client.get(f"/api/nodes/{node['id']}/datasets").json()
    assert datasets == [{
        "id": datasets[0]["id"], "name": "numbers", "schema": "main", "type": "TABLE", "columns": ["n"],
    }]
    assert client.post("/api/nodes/attach", json={"path": str(tmp_path / 'missing.db')}).status_code == 404
    assert client.post("/api/nodes/attach", json={"path": str(tmp_path / 'bad.csv')}).status_code == 400
    assert client.delete(f"/api/nodes/{node['id']}").status_code == 204
    assert db.exists()


@pytest.mark.skeleton
def test_uploaded_sql_blocks_external_files_but_queries_registered_view(client, tmp_path):
    secret = tmp_path / "secret.txt"
    secret.write_text("private")
    node = upload(client, "items.csv", b"name\nAda\n")
    url = f"/api/nodes/{node['id']}/sql"

    assert client.post(url, json={"sql": "SELECT * FROM main.items"}).status_code == 200
    assert client.post(url, json={"sql": "SELECT content FROM read_text('/etc/hosts')"}).status_code == 422
    assert client.post(url, json={"sql": f"SELECT * FROM glob('{secret}')"}).status_code == 422


def test_attached_sql_blocks_external_files_but_queries_database_table(client, tmp_path):
    db = tmp_path / "existing.duckdb"
    secret = tmp_path / "secret.txt"
    secret.write_text("private")
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE TABLE numbers AS SELECT 1 AS n")
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    url = f"/api/nodes/{node['id']}/sql"

    response = client.post(url, json={"sql": "SELECT * FROM numbers"})
    assert response.status_code == 200, response.text
    assert response.json()["rows"] == [{"n": 1}]
    assert client.post(url, json={"sql": f"SELECT content FROM read_text('{secret}')"}).status_code == 422


def test_dataset_ids_distinguish_schemas_and_slashes(client, tmp_path):
    db = tmp_path / "schemas.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE SCHEMA other")
        con.execute("CREATE TABLE main.items AS SELECT 'main' AS source")
        con.execute("CREATE TABLE other.items AS SELECT 'other' AS source")
        con.execute("CREATE TABLE other.\"with/slash\" AS SELECT 'slash' AS source")

    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    datasets = client.get(f"/api/nodes/{node['id']}/datasets").json()
    assert [(item["schema"], item["name"]) for item in datasets] == [
        ("main", "items"), ("other", "items"), ("other", "with/slash")
    ]
    assert len({item["id"] for item in datasets}) == 3
    for dataset, expected in zip(datasets, ("main", "other", "slash")):
        response = client.post(
            f"/api/nodes/{node['id']}/datasets/{dataset['id']}/query", json={}
        )
        assert response.status_code == 200, response.text
        assert response.json()["rows"] == [{"source": expected}]


def test_dataset_list_includes_columns_for_every_table(client, tmp_path):
    db = tmp_path / "columns.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute('CREATE TABLE another(id BIGINT, active BOOLEAN, note VARCHAR)')
        con.execute('CREATE TABLE "odd table"("first field" INTEGER, second VARCHAR)')

    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    datasets = client.get(f"/api/nodes/{node['id']}/datasets").json()

    assert datasets == [
        {
            "id": datasets[0]["id"], "name": "another", "schema": "main", "type": "TABLE",
            "columns": ["id", "active", "note"],
        },
        {
            "id": datasets[1]["id"], "name": "odd table", "schema": "main", "type": "TABLE",
            "columns": ["first field", "second"],
        },
    ]


@pytest.mark.skeleton
def test_query_pages_repeated_filters_ordered_multisort_and_null_metadata(client):
    node = upload(
        client,
        "items.csv",
        b"category,name,price,rank\nx,alpha,10,2\nx,alpine,20,1\nx,beta,,3\ny,alto,30,4\n",
    )
    url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'items')['id']}/query"
    response = client.post(url, json={
        "page": 1,
        "page_size": 1,
        "filters": [
            {"column": "category", "operator": "=", "value": "x"},
            {"column": "name", "operator": "starts_with", "value": "al"},
            {"column": "price", "operator": ">=", "value": 10},
            {"column": "price", "operator": "<=", "value": 20},
        ],
        "sorts": [
            {"column": "category", "direction": "asc"},
            {"column": "price", "direction": "desc"},
        ],
    })
    assert response.status_code == 200, response.text
    body = response.json()
    assert body["rows"] == [{"category": "x", "name": "alpine", "price": 20, "rank": 1}]
    assert (body["page"], body["page_size"], body["total_rows"], body["total_pages"]) == (1, 1, 2, 2)
    assert body["elapsed_ms"] >= 0
    columns = {column["name"]: column for column in body["columns"]}
    assert columns["price"]["numeric"] is True
    assert columns["name"]["numeric"] is False
    assert columns["price"]["null_fraction"] == 0.0


@pytest.mark.skeleton
def test_query_filter_connectors_fold_left_to_right(client):
    node = upload(
        client,
        "items.csv",
        b"category,name,price\nx,alpha,10\nx,alpine,20\nx,beta,\ny,alto,30\ny,bravo,40\n",
    )
    url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'items')['id']}/query"
    response = client.post(url, json={"filters": [
        {"column": "category", "operator": "=", "value": "x", "connector": "or"},
        {"column": "name", "operator": "=", "value": "alto", "connector": "or"},
        {"column": "price", "operator": ">=", "value": 20, "connector": "and"},
    ]})

    assert response.status_code == 200, response.text
    assert response.json()["rows"] == [
        {"category": "x", "name": "alpine", "price": 20},
        {"category": "y", "name": "alto", "price": 30},
    ]
    assert 'WHERE (("category" = \'x\' OR "name" = \'alto\') AND "price" >= 20)' in response.json()["sql"]


@pytest.mark.skeleton
def test_sql_query_pages_with_metadata_and_safe_values(client):
    node = upload(
        client,
        "items.csv",
        b"name,value,day\nalpha,9007199254740993,2025-01-02\nbeta,,\n",
    )
    response = client.post(f"/api/nodes/{node['id']}/sql", json={
        "sql": 'SELECT name, value, day FROM "main"."items" ORDER BY name;',
        "page": 1,
        "page_size": 1,
    })
    assert response.status_code == 200, response.text
    body = response.json()
    assert body["sql"] == 'SELECT name, value, day FROM "main"."items" ORDER BY name;'
    assert body["rows"] == [{"name": "alpha", "value": "9007199254740993", "day": "2025-01-02"}]
    assert (body["page"], body["page_size"], body["total_rows"], body["total_pages"]) == (1, 1, 2, 2)
    columns = {column["name"]: column for column in body["columns"]}
    assert columns["name"] == {
        "name": "name", "type": "VARCHAR", "numeric": False,
        "profile_kind": "categorical", "null_fraction": 0.0,
    }
    assert columns["value"]["numeric"] is True
    assert columns["value"]["profile_kind"] == "numeric"
    assert columns["value"]["null_fraction"] == 0.5
    assert columns["day"]["profile_kind"] == "date"
    assert body["elapsed_ms"] >= 0


@pytest.mark.parametrize("exotic", [False, True])
@pytest.mark.skeleton
def test_arrow_query_matches_json_pages_and_metadata(client, exotic):
    import pyarrow as pa

    node = upload(client, "arrow.csv", b"id,name\n1,alpha\n2,beta\n3,\n")
    fields = "id, name, 9007199254740993::BIGINT AS big, 18446744073709551615::UBIGINT AS unsigned, 'NaN'::DOUBLE AS nan, from_hex('00ff') AS blob"
    if exotic:
        fields += ", DATE '2025-01-02' AS day, TIMESTAMP '2025-01-02 03:04:05.123456' AS stamp, 12.345::DECIMAL(9,3) AS decimal, 170141183460469231731687303715884105727::HUGEINT AS huge, [1, NULL] AS nested, {'x': 1} AS object, INTERVAL '2 days' AS duration"
    sql = f"SELECT {fields} FROM arrow"
    endpoint = f"/api/nodes/{node['id']}/sql"
    for page in [1, 2, 4]:
        body = {"sql": sql, "page": page, "page_size": 1, "sorts": [{"column": "id", "direction": "desc"}]}
        expected = client.post(endpoint, json=body).json()
        response = client.post(endpoint, json=body, headers={"Accept": backend_app.ARROW_MEDIA_TYPE})
        assert response.status_code == 200
        assert response.headers["content-type"] == backend_app.ARROW_MEDIA_TYPE
        assert response.headers["vary"] == "Accept"
        table = pa.ipc.open_stream(response.content).read_all()
        metadata = json.loads(table.schema.metadata[b"quark"])
        encoded_columns = metadata.pop("json_columns")
        actual = [{name: json.loads(value) if name in encoded_columns else safe(value) for name, value in row.items()} for row in table.to_pylist()]
        assert actual == expected.pop("rows")
        assert pa.types.is_int64(table.schema.field("id").type)
        metadata.pop("elapsed_ms")
        expected.pop("elapsed_ms")
        assert metadata == expected

    dataset_id = dataset(client, node, "arrow")["id"]
    response = client.post(f"/api/nodes/{node['id']}/datasets/{dataset_id}/query", json={
        "filters": [{"column": "id", "operator": ">", "value": 1}],
    }, headers={"Accept": backend_app.ARROW_MEDIA_TYPE})
    assert pa.ipc.open_stream(response.content).read_all().num_rows == 2
    rejected = client.post(endpoint, json={"sql": "DROP TABLE arrow"}, headers={"Accept": backend_app.ARROW_MEDIA_TYPE})
    assert rejected.status_code == 422
    assert "detail" in rejected.json()


def test_sql_result_controls_filter_sort_categories_and_profile(client):
    node = upload(client, "items.csv", b"category,price\na,10\na,20\nb,30\n")
    sql = 'SELECT category, sum(price) AS total FROM "main"."items" GROUP BY category'
    base = f"/api/nodes/{node['id']}/sql"

    response = client.post(base, json={
        "sql": sql,
        "filters": [{"column": "category", "operator": "=", "value": "a"}],
        "sorts": [{"column": "total", "direction": "desc"}],
    })
    assert response.status_code == 200, response.text
    assert response.json()["rows"] == [{"category": "a", "total": 30.0}]
    assert 'WHERE "category" = \'a\'' in response.json()["sql"]
    assert 'ORDER BY "total" DESC' in response.json()["sql"]

    values = client.post(base + "/columns/category/values?search=b", json={"sql": sql})
    assert values.status_code == 200, values.text
    assert values.json()["values"] == [{"value": "b", "count": 1}]

    stats = client.post(base + "/columns/total/stats", json={
        "sql": sql,
        "filters": [{"column": "category", "operator": "=", "value": "a"}],
    })
    assert stats.status_code == 200, stats.text
    assert (stats.json()["kind"], stats.json()["row_count"], stats.json()["mean"]) == ("numeric", 1, 30.0)


@pytest.mark.parametrize("sql", [
    "SELECT 1 AS value -- trailing",
    "SELECT 1 AS value; -- trailing",
    "SELECT 1 AS value /* trailing */",
    "SELECT 1 AS value; /* trailing */",
])
@pytest.mark.skeleton
def test_sql_query_accepts_trailing_comments(client, sql):
    node = upload(client, "items.csv", b"name\nAda\n")
    response = client.post(f"/api/nodes/{node['id']}/sql", json={"sql": f"  {sql}  "})

    assert response.status_code == 200, response.text
    assert response.json()["rows"] == [{"value": 1}]
    assert response.json()["sql"] == sql


@pytest.mark.parametrize("sql", [
    "", "   ", "UPDATE data SET name = 'x'", "CREATE TABLE x(i INTEGER)",
    "DELETE FROM data", "INSERT INTO data VALUES ('x', 1, NULL)",
    "COPY data TO '/tmp/items.csv'", "ATTACH '/tmp/items.duckdb'", "PRAGMA version",
    "SELECT 1; SELECT 2",
])
@pytest.mark.skeleton
def test_sql_query_rejects_non_select_blank_and_multiple_statements(client, sql):
    node = upload(client, "items.csv", b"name,value\na,1\n")
    response = client.post(f"/api/nodes/{node['id']}/sql", json={"sql": sql})
    assert response.status_code == 422
    assert "only one read-only SELECT" in response.json()["detail"]


@pytest.mark.parametrize("payload", [
    {"page": 0},
    {"page_size": 1001},
    {"filters": [{"column": "missing", "operator": "=", "value": "x"}]},
    {"filters": [{"column": "name", "operator": "bogus", "value": "x"}]},
    {"filters": [{"column": "name", "operator": "=", "value": "x", "connector": "xor"}]},
    {"sorts": [{"column": "missing", "direction": "asc"}]},
    {"sorts": [{"column": "name", "direction": "sideways"}]},
])
@pytest.mark.skeleton
def test_query_rejects_invalid_paging_and_metadata(client, payload):
    node = upload(client, "x.csv", b'name,value\na,1\n')
    response = client.post(f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'x')['id']}/query", json=payload)
    assert response.status_code == 422


@pytest.mark.skeleton
def test_filter_operators_and_bound_values(client):
    node = upload(client, "x.csv", b'name,value\nalpha,1\nalpine,2\nbeta,\n')
    url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'x')['id']}/query"
    checks = [
        ({"column": "name", "operator": "contains", "value": "ph"}, 1),
        ({"column": "name", "operator": "ends_with", "value": "a"}, 2),
        ({"column": "name", "operator": "!=", "value": "alpha"}, 2),
        ({"column": "value", "operator": "is_null"}, 1),
        ({"column": "value", "operator": "not_null"}, 2),
        ({"column": "value", "operator": ">", "value": 1}, 1),
        ({"column": "value", "operator": "between", "value": [1, 2]}, 2),
        ({"column": "value", "operator": "between", "value": ["1", "2"]}, 2),
        ({"column": "name", "operator": "between", "value": ["alpha", "alpine"]}, 2),
    ]
    for condition, expected in checks:
        response = client.post(url, json={"filters": [condition]})
        assert response.status_code == 200, response.text
        assert response.json()["total_rows"] == expected

    injection = client.post(url, json={"filters": [{"column": "name", "operator": "=", "value": "' OR true --"}]})
    assert injection.json()["total_rows"] == 0
    assert client.post(url, json={"filters": [{"column": "value", "operator": "contains", "value": "1"}]}).status_code == 422
    assert client.post(url, json={"filters": [{"column": "name", "operator": "="}]}).status_code == 422
    assert client.post(url, json={"filters": [{"column": "value", "operator": ">", "value": "not-a-number"}]}).status_code == 422
    for bounds in ([], [1], [1, 2, 3], [1, None], "1,2"):
        assert client.post(url, json={"filters": [{"column": "value", "operator": "between", "value": bounds}]}).status_code == 422
    assert client.post(f"/api/nodes/{node['id']}/datasets/missing/query", json={}).status_code == 404


def test_query_preserves_large_integers_and_filters_exactly(client, tmp_path):
    db = tmp_path / "integers.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("""
            CREATE TABLE integers(signed BIGINT, unsigned UBIGINT, ordinary INTEGER);
            INSERT INTO integers VALUES
              (9007199254740993, 18446744073709551615, 42),
              (9007199254740992, 18446744073709551614, 43),
              (9007199254740994, 18446744073709551613, 44)
        """)
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'integers')['id']}/query"

    response = client.post(url, json={"sorts": [{"column": "ordinary", "direction": "asc"}]})
    assert response.status_code == 200, response.text
    assert response.json()["rows"][0] == {
        "signed": "9007199254740993",
        "unsigned": "18446744073709551615",
        "ordinary": 42,
    }

    for condition in (
        {"column": "signed", "operator": "=", "value": "9007199254740993"},
        {"column": "unsigned", "operator": "in", "value": ["18446744073709551615"]},
    ):
        filtered = client.post(url, json={"filters": [condition]})
        assert filtered.status_code == 200, filtered.text
        assert filtered.json()["total_rows"] == 1
        assert filtered.json()["rows"][0]["ordinary"] == 42

    stats = client.get(url.removesuffix("/query") + "/columns/signed/stats")
    assert stats.status_code == 200, stats.text
    body = stats.json()
    assert body["kind"] == "numeric"
    assert (body["min"], body["max"]) == ("9007199254740992", "9007199254740994")
    assert body["histogram"] == [
        {"lower": "9007199254740992", "upper": "9007199254740993", "count": 2},
        {"lower": "9007199254740994", "upper": "9007199254740994", "count": 1},
    ]


def test_category_values_are_distinct_counted_safe_and_text_only(client, tmp_path):
    db = tmp_path / "categories.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("""
            CREATE TABLE items(category VARCHAR, amount INTEGER);
            INSERT INTO items VALUES
              ('beta', 1), ('beta', 2), ('O''Reilly', 3),
              (''' OR true --', 4), (NULL, 5)
        """)
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'items')['id']}"

    response = client.get(base + "/columns/category/values")
    assert response.status_code == 200, response.text
    assert response.json() == {
        "values": [
            {"value": "beta", "count": 2},
            {"value": "' OR true --", "count": 1},
            {"value": "O'Reilly", "count": 1},
        ],
        "total": 3,
        "offset": 0,
        "limit": 200,
        "has_more": False,
    }
    assert client.get(base + "/columns/category/values", params={"search": "' OR true --"}).json()["values"] == [
        {"value": "' OR true --", "count": 1}
    ]
    assert client.get(base + "/columns/amount/values").status_code == 422
    assert client.get(base + "/columns/missing/values").status_code == 404
    assert client.get(f"/api/nodes/{node['id']}/datasets/missing/columns/category/values").status_code == 404


@pytest.mark.python_only
def test_category_values_do_not_share_a_connection_concurrently(tmp_path, monkeypatch):
    db = tmp_path / "categories.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE TABLE items AS SELECT 'value-' || i AS category FROM range(100) t(i)")

    original_connect = duckdb.connect

    # ponytail: deterministic shared-cursor race without a production test hook.
    class GuardedConnection:
        def __init__(self, con):
            self.con = con
            self.executing = threading.Lock()

        def __getattr__(self, name):
            return getattr(self.con, name)

        def execute(self, *args, **kwargs):
            if not self.executing.acquire(blocking=False):
                raise RuntimeError("shared DuckDB connection used concurrently")
            try:
                time.sleep(0.02)
                return self.con.execute(*args, **kwargs)
            finally:
                self.executing.release()

    monkeypatch.setattr(backend_app.duckdb, "connect", lambda *args, **kwargs: GuardedConnection(original_connect(*args, **kwargs)))
    with make_client(tmp_path, raise_server_exceptions=False) as client:
        node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
        dataset_id = dataset(client, node, "items")["id"]
        url = f"/api/nodes/{node['id']}/datasets/{dataset_id}/columns/category/values"
        barrier = threading.Barrier(8)

        def get_values(search):
            barrier.wait()
            return client.get(url, params={"search": search})

        with ThreadPoolExecutor(max_workers=8) as executor:
            responses = list(executor.map(get_values, map(str, range(8))))

    assert all(response.status_code == 200 for response in responses)


def test_category_values_are_paged_and_searchable(client, tmp_path):
    db = tmp_path / "many-categories.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE TABLE items AS SELECT printf('value-%03d', i) AS category FROM range(601) t(i)")
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'items')['id']}/columns/category/values"

    first = client.get(url).json()
    assert len(first["values"]) == 200
    assert first == {
        "values": [{"value": f"value-{i:03d}", "count": 1} for i in range(200)],
        "total": 601,
        "offset": 0,
        "limit": 200,
        "has_more": True,
    }
    second = client.get(url, params={"offset": 200}).json()
    assert second["values"][0]["value"] == "value-200"
    assert second["values"][-1]["value"] == "value-399"
    assert (second["total"], second["offset"], second["limit"], second["has_more"]) == (601, 200, 200, True)

    searched = client.get(url, params={"search": "VALUE-59", "limit": 3}).json()
    assert searched == {
        "values": [{"value": f"value-{i}", "count": 1} for i in range(590, 593)],
        "total": 10,
        "offset": 0,
        "limit": 3,
        "has_more": True,
    }
    assert client.get(url, params={"offset": -1}).status_code == 422
    assert client.get(url, params={"limit": 0}).status_code == 422
    assert client.get(url, params={"limit": 501}).status_code == 422


@pytest.mark.skeleton
def test_in_filter_single_multi_and_validation(client):
    node = upload(client, "items.csv", b"category,kind\na,x\nb,x\nc,y\n' OR true --,z\n")
    url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'items')['id']}/query"

    checks = [
        ({"column": "category", "operator": "in", "value": ["a"]}, 1),
        ({"column": "category", "operator": "in", "value": ["a", "b"]}, 2),
        ({"column": "category", "operator": "in", "value": ["' OR true --"]}, 1),
    ]
    for condition, expected in checks:
        response = client.post(url, json={"filters": [condition]})
        assert response.status_code == 200, response.text
        assert response.json()["total_rows"] == expected

    combined = client.post(url, json={"filters": [
        {"column": "category", "operator": "in", "value": ["a", "b", "c"]},
        {"column": "kind", "operator": "=", "value": "x"},
    ]})
    assert combined.status_code == 200, combined.text
    assert combined.json()["total_rows"] == 2
    for value in ([], "a", None):
        response = client.post(url, json={"filters": [{"column": "category", "operator": "in", "value": value}]})
        assert response.status_code == 422


def test_numeric_stats_histogram_and_json_safe_values(client, tmp_path):
    db = tmp_path / "types.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("""
            CREATE TABLE values AS
            SELECT * FROM (VALUES
              (DATE '2025-01-02', DECIMAL '1.25', 1.0),
              (DATE '2025-01-03', DECIMAL '2.50', 'NaN'::DOUBLE),
              (NULL, NULL, 'Infinity'::DOUBLE)
            ) t(day, amount, floating)
        """)
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'values')['id']}"
    query = client.post(base + "/query", json={"page_size": 10})
    assert query.status_code == 200, query.text
    rows = query.json()["rows"]
    assert rows[0]["day"] == "2025-01-02"
    assert rows[0]["amount"] == 1.25
    assert rows[1]["floating"] is None
    assert rows[2]["floating"] is None

    stats = client.get(base + "/columns/amount/stats")
    assert stats.status_code == 200, stats.text
    body = stats.json()
    assert body["kind"] == "numeric"
    assert body["type"].startswith("DECIMAL")
    assert body["row_count"] == 3
    assert body["non_null_count"] == 2
    assert body["null_count"] == 1
    assert body["null_fraction"] == pytest.approx(1 / 3)
    assert body["min"] == 1.25
    assert body["max"] == 2.5
    assert body["p25"] <= body["median"] <= body["p75"]
    assert 1 <= len(body["histogram"]) <= 20
    assert sum(bin_["count"] for bin_ in body["histogram"]) == 2
    floating = client.get(base + "/columns/floating/stats")
    assert floating.status_code == 200
    assert floating.json()["kind"] == "numeric"
    assert sum(bin_["count"] for bin_ in floating.json()["histogram"]) == 1
    date_stats = client.get(base + "/columns/day/stats")
    assert date_stats.status_code == 200, date_stats.text
    assert date_stats.json()["kind"] == "date"
    assert date_stats.json()["histogram"] == [
        {"lower": "2025-01-02", "upper": "2025-01-02", "count": 1},
        {"lower": "2025-01-03", "upper": "2025-01-03", "count": 1},
    ]
    assert client.get(base + "/columns/missing/stats").status_code == 404


@pytest.mark.python_only
def test_safe_serializes_unsafe_aggregate_integers():
    assert safe(2**53 - 1) == 2**53 - 1
    assert safe(2**53) == "9007199254740992"
    assert page_count(9007199254740993, 1) == 9007199254740993
    assert page_count(10, 3) == 4


@pytest.mark.skeleton
def test_missing_nodes_and_stale_registry_are_not_active(tmp_path):
    (tmp_path / "registry.json").write_text(json.dumps([{
        "id": "gone", "name": "gone.csv", "kind": "upload", "source": str(tmp_path / "gone.csv")
    }]))
    with make_client(tmp_path) as client:
        assert client.get("/api/nodes").json() == []
        assert client.get("/api/nodes/gone/datasets").status_code == 404


def test_profile_kinds_and_categorical_and_date_stats(client, tmp_path):
    db = tmp_path / "profiles.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("""
            CREATE TYPE mood AS ENUM ('happy', 'sad');
            CREATE TABLE profiles(category VARCHAR, flag BOOLEAN, mood mood, day DATE, moment TIMESTAMP, empty_day DATE, amount INTEGER);
            INSERT INTO profiles VALUES
              ('red', true, 'happy', DATE '2025-01-01', TIMESTAMP '2025-01-01 10:00:00', NULL, 1),
              ('red', false, 'happy', DATE '2025-01-02', TIMESTAMP '2025-01-02 10:00:00', NULL, 2),
              ('blue', NULL, 'sad', NULL, NULL, NULL, 3),
              (NULL, true, NULL, DATE '2025-01-04', TIMESTAMP '2025-01-04 10:00:00', NULL, 4)
        """)
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'profiles')['id']}"

    query = client.post(base + "/query", json={}).json()
    kinds = {column["name"]: column["profile_kind"] for column in query["columns"]}
    assert kinds == {
        "category": "categorical", "flag": "categorical", "mood": "categorical",
        "day": "date", "moment": "date", "empty_day": "date", "amount": "numeric",
    }

    category = client.get(base + "/columns/category/stats")
    assert category.status_code == 200, category.text
    assert category.json() == {
        "kind": "categorical", "type": "VARCHAR", "row_count": 4, "non_null_count": 3, "null_count": 1,
        "null_fraction": 0.25, "distinct_count": 2,
        "top_values": [{"value": "red", "count": 2}, {"value": "blue", "count": 1}],
    }
    day = client.get(base + "/columns/day/stats")
    assert day.status_code == 200, day.text
    assert day.json()["kind"] == "date"
    assert day.json()["distinct_count"] == 3
    assert (day.json()["min"], day.json()["max"]) == ("2025-01-01", "2025-01-04")
    assert sum(bin_["count"] for bin_ in day.json()["histogram"]) == 3
    empty_day = client.get(base + "/columns/empty_day/stats")
    assert empty_day.json()["kind"] == "date"
    assert (empty_day.json()["min"], empty_day.json()["max"], empty_day.json()["histogram"]) == (None, None, [])


def test_time_profile_has_no_year_breakdown(client, tmp_path):
    db = tmp_path / "times.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE TABLE times (clock TIME)")
        con.execute("INSERT INTO times VALUES (TIME '08:30:00'), (TIME '17:45:00'), (NULL)")
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'times')['id']}"

    stats = client.get(base + "/columns/clock/stats")
    assert stats.status_code == 200, stats.text
    assert (stats.json()["min"], stats.json()["max"], stats.json()["year_counts"]) == ("08:30:00", "17:45:00", [])


@pytest.mark.skeleton
def test_query_dedupes_filtered_multi_column_rows_and_validates_keys(client):
    node = upload(client, "dedupe.csv", b"group,kind,score,label\na,x,1,first\na,x,3,second\na,y,2,third\nb,x,4,fourth\n")
    url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'dedupe')['id']}/query"
    response = client.post(url, json={
        "filters": [{"column": "group", "operator": "in", "value": ["a", "b"]}],
        "dedupe_columns": ["group", "kind"],
        "sorts": [{"column": "score", "direction": "desc"}],
        "page_size": 10,
    })
    assert response.status_code == 200, response.text
    assert response.json()["rows"] == [
        {"group": "b", "kind": "x", "score": 4, "label": "fourth"},
        {"group": "a", "kind": "x", "score": 3, "label": "second"},
        {"group": "a", "kind": "y", "score": 2, "label": "third"},
    ]
    assert (response.json()["total_rows"], response.json()["total_pages"]) == (3, 1)
    assert client.post(url, json={"dedupe_columns": ["group", "group"]}).status_code == 422
    assert client.post(url, json={"dedupe_columns": ["missing"]}).status_code == 422


@pytest.mark.skeleton
def test_builder_query_returns_equivalent_executable_sql(client):
    node = upload(
        client,
        "dedupe.csv",
        b"group,kind,score,label\na,O'Reilly,1,first\na,O'Reilly,3,second\na,x,2,third\nb,O'Reilly,4,fourth\n",
    )
    url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'dedupe')['id']}/query"
    built = client.post(url, json={
        "filters": [{"column": "kind", "operator": "=", "value": "O'Reilly"}],
        "dedupe_columns": ["group", "kind"],
        "sorts": [{"column": "score", "direction": "desc"}],
        "page_size": 10,
    })
    assert built.status_code == 200, built.text
    body = built.json()
    assert "?" not in body["sql"]

    executed = client.post(f"/api/nodes/{node['id']}/sql", json={"sql": body["sql"], "page_size": 10})
    assert executed.status_code == 200, executed.text
    assert executed.json()["rows"] == body["rows"]
    assert executed.json()["total_rows"] == body["total_rows"]


def test_filtered_deduped_query_metadata_and_stats_share_rows(client):
    node = upload(client, "scoped.csv", b"group,category,amount\nscope,alpha,1\nscope,,2\nother,beta,100\nother,beta,200\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'scoped')['id']}"
    request = {
        "filters": [{"column": "group", "operator": "=", "value": "scope"}],
        "dedupe_columns": ["group"],
    }

    query = client.post(base + "/query", json=request)
    assert query.status_code == 200, query.text
    body = query.json()
    assert body["total_rows"] == 1
    assert {column["name"]: column["null_fraction"] for column in body["columns"]}["category"] == 0.0

    stats = client.post(base + "/columns/category/stats", json=request)
    assert stats.status_code == 200, stats.text
    assert stats.json()["row_count"] == 1
    assert stats.json()["null_count"] == 0
    assert stats.json()["top_values"] == [{"value": "alpha", "count": 1}]
    amount = client.post(base + "/columns/amount/stats", json=request)
    assert amount.status_code == 200, amount.text
    assert (amount.json()["min"], amount.json()["max"]) == (1, 1)


def test_deduped_query_without_sorts_keeps_each_groups_first_row_in_source_order(client):
    # No sort: each group keeps its first row and the kept rows stay in source order. 200,000 rows
    # spread the work over threads, so keeping any row of a group cannot pass by luck, and `id`
    # counts down, so ordering by the columns would keep each group's last row instead.
    count = 200_000
    content = "group,id,label\n" + "".join(f"{i * 3 % 7},{count - i},row{i}\n" for i in range(count))
    node = upload(client, "unsorted.csv", content.encode())
    url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'unsorted')['id']}/query"
    response = client.post(url, json={"dedupe_columns": ["group"], "page_size": 10})
    assert response.status_code == 200, response.text
    assert response.json()["rows"] == [
        {"group": i * 3 % 7, "id": count - i, "label": f"row{i}"} for i in range(7)
    ]


def test_deduped_query_breaks_sort_ties_by_source_position(client):
    # A tie on the sort falls to the row's position in its source, first row first, for the row a
    # group keeps, the order of the kept rows and the stats over them. Each group has about 2,857
    # rows on the top score; `id` counts down, so a tie-break on the columns would keep the last.
    count = 200_000
    content = "group,score,id,label\n" + "".join(
        f"{i * 3 % 7},{i // 7 % 10},{count - i},row{i}\n" for i in range(count)
    )
    node = upload(client, "tied.csv", content.encode())
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'tied')['id']}"
    request = {"dedupe_columns": ["group"], "sorts": [{"column": "score", "direction": "desc"}]}

    response = client.post(base + "/query", json={**request, "page_size": 10})
    assert response.status_code == 200, response.text
    # Rows 63 to 69 are the first to score 9, one per group.
    assert response.json()["rows"] == [
        {"group": i * 3 % 7, "score": 9, "id": count - i, "label": f"row{i}"} for i in range(63, 70)
    ]

    stats = client.post(base + "/columns/id/stats", json=request)
    assert stats.status_code == 200, stats.text
    body = stats.json()
    assert (body["row_count"], body["min"], body["max"]) == (7, count - 69, count - 63)


def order_terms(sql):
    """How many terms each dedupe window (one with a PARTITION BY) and the statement order by."""
    tree = json.loads(duckdb.execute("SELECT json_serialize_sql(?)", [sql]).fetchone()[0])
    assert tree["error"] is False, tree
    windows = []

    def walk(node):
        if isinstance(node, dict):
            if node.get("class") == "WINDOW" and node.get("partitions"):
                windows.append(len(node["orders"]))
            for value in node.values():
                walk(value)
        elif isinstance(node, list):
            for value in node:
                walk(value)

    walk(tree)
    modifiers = tree["statements"][0]["node"]["modifiers"]
    return windows, [len(item["orders"]) for item in modifiers if item["type"] == "ORDER_MODIFIER"]


def test_deduped_view_sql_orders_by_the_sorts_then_one_position_at_any_width(client):
    # A deduped View's SQL orders its window and its rows by the two sorts and one position term,
    # however many columns the View has, so its cost does not grow with the View's width.
    for width in (3, 60):
        header = ",".join(f"c{index}" for index in range(width))
        row = ",".join(str(index) for index in range(width))
        node = upload(client, f"wide{width}.csv", f"{header}\n{row}\n{row}\n".encode())
        url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, f'wide{width}')['id']}/query"
        response = client.post(url, json={
            "dedupe_columns": ["c0"],
            "sorts": [{"column": "c1", "direction": "desc"}, {"column": "c2", "direction": "asc"}],
        })
        assert response.status_code == 200, response.text
        windows, outer = order_terms(response.json()["sql"])
        assert windows and set(windows) == {3}, (width, windows)
        assert outer == [3], (width, outer)


def numbering_filters(sql):
    """The WHERE clause, as JSON text, of each SELECT that numbers its rows with `row_number() OVER ()`."""
    tree = json.loads(duckdb.execute("SELECT json_serialize_sql(?)", [sql]).fetchone()[0])
    assert tree["error"] is False, tree
    found = []

    def walk(node):
        if isinstance(node, dict):
            if any(
                item.get("type") == "WINDOW_ROW_NUMBER" and not item["partitions"] and not item["orders"]
                for item in node.get("select_list") or []
            ):
                found.append(json.dumps(node["where_clause"]))
            for value in node.values():
                walk(value)
        elif isinstance(node, list):
            for value in node:
                walk(value)

    walk(tree)
    return found


def test_deduped_view_sql_numbers_rows_after_the_filters(client):
    # The position is numbered over the filtered rows, so a filter can prune the scan.
    node = upload(client, "pruned.csv", b"id,grp,price\n1,a,5\n2,a,6\n3,b,7\n")
    url = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'pruned')['id']}/query"
    response = client.post(url, json={
        "filters": [{"column": "id", "operator": ">", "value": 1}],
        "sorts": [{"column": "price", "direction": "desc"}],
        "dedupe_columns": ["grp"],
    })
    assert response.status_code == 200, response.text
    filters = numbering_filters(response.json()["sql"])
    assert filters and all('"id"' in where for where in filters), response.json()["sql"]


def test_deduped_aggregate_view_keeps_the_same_rows_on_every_request(client):
    # The app's aggregate View orders by every group key, so each row's position is stable even
    # though the GROUP BY runs over threads: every request keeps each group's first row.
    count = 600_000
    content = "a,b\n" + "".join(f"{i % 50},{i // 50 % 100 + i % 50}\n" for i in range(count))
    node = upload(client, "grouped.csv", content.encode())
    sql = (
        'SELECT "a", "b", count("a") AS "count" FROM (SELECT * FROM "grouped") AS filtered '
        'GROUP BY "a", "b" ORDER BY "a", "b"'
    )
    url = f"/api/nodes/{node['id']}/sql"
    expected = [{"a": a, "b": a, "count": count // 5000} for a in range(50)]
    # The same request three times (live, while its result builds, from the result), then
    # requests that differ only by an always-true filter.
    always_true = [[{"column": "count", "operator": ">", "value": -floor}] for floor in (1, 2, 3)]
    for filters in [[], [], [], *always_true]:
        response = client.post(url, json={"sql": sql, "dedupe_columns": ["a"], "filters": filters})
        assert response.status_code == 200, response.text
        assert response.json()["rows"] == expected, filters


def mutation_sql(source_sql, columns, index, expression, alias):
    """`buildMutationSql` (frontend/src/lib/mutation-sql.ts): the View with a formula column at `index`."""
    select = [f'"{column}"' for column in columns]
    select.insert(index, f'{expression} AS "{alias}"')
    return f"SELECT {', '.join(select)} FROM (\n{source_sql}\n) AS mutation_source"


def replacement_sql(source_sql, columns, target, expression):
    """`buildColumnReplacementSql`: the View with `target` replaced in place by a formula of the same name."""
    index = columns.index(target)
    return mutation_sql(source_sql, columns[:index] + columns[index + 1:], index, expression, target)


def cell_edit_sql(source_sql, columns, row_number, target, value):
    """`buildCellEditSql`: the View with one cell, found by its row number, set to `value`."""
    select = [
        f'CASE WHEN "__quark_row_number" = {row_number} THEN cast_to_type(\'{value}\', "{column}") '
        f'ELSE "{column}" END AS "{column}"' if column == target else f'"{column}"'
        for column in columns
    ]
    return (
        f"SELECT {', '.join(select)} FROM (\nSELECT *, row_number() OVER () AS \"__quark_row_number\" "
        f"FROM (\n{source_sql}\n) AS cell_edit_source\n) AS cell_edit_numbered"
    )


def wait_for_columnar_cache(path):
    """On the Rust backend, waits until the upload reads its columnar cache; Python has none."""
    if os.environ.get("QUARK_TEST_BACKEND") != "rust":
        return
    deadline = time.monotonic() + 60
    while not list((path / ".quark-cache" / "columnar").glob("*.duckdb")):
        assert time.monotonic() < deadline, "the columnar import never finished"
        time.sleep(0.05)
    # ponytail: the server forgets the live-file engines just after the file lands; no route says when.
    time.sleep(0.5)


def cached_view_and_truth(client, tmp_path, name, content, count):
    """Uploads the CSV `content`, whose `id` counts down from `count`, and waits for its columnar
    cache. Returns its project View and DuckDB holding the same CSV as `src`, with `pos` its row's
    source position."""
    path = tmp_path / "expected" / name
    path.parent.mkdir(exist_ok=True)
    path.write_text(content)
    node = upload(client, name, content.encode())
    view = next(view for view in client.get("/api/projects/default/views").json() if view["source_id"] == node["id"])
    wait_for_columnar_cache(tmp_path)
    truth = duckdb.connect()
    truth.execute(f"CREATE TABLE src AS SELECT *, {count} - id AS pos FROM read_csv(?)", [str(path)])
    return view, truth


def first_rows(truth, view, request):
    """The page of `view` (SQL over `src` that keeps `pos`) that dedupe `request` keeps: per key, the
    first row by the sorts, then by source position, in that order."""
    key = request["dedupe_columns"][0]
    order = ", ".join([*(f'"{s["column"]}" {s["direction"]}' for s in request["sorts"]), "pos"])
    page, size = request.get("page", 1), request.get("page_size", 100)
    cursor = truth.execute(
        f"SELECT * EXCLUDE (pos) FROM ({view}) "
        f'QUALIFY row_number() OVER (PARTITION BY "{key}" ORDER BY {order}) = 1 '
        f"ORDER BY {order} LIMIT {size} OFFSET {(page - 1) * size}"
    )
    names = [item[0] for item in cursor.description]
    return [dict(zip(names, row)) for row in cursor.fetchall()]


def by(column, direction):
    return {"column": column, "direction": direction}


def test_deduped_mutation_views_keep_each_groups_first_row_over_every_row(client, tmp_path):
    # A View the user changed (a formula, a replaced column, an edited cell) keeps, per dedupe group,
    # its first row by the sorts, then by source position, and evaluates every formula over all of
    # the View's rows. The answer comes from DuckDB over the same CSV with the position spelled out.
    # Formulas that read other rows (a window, a cell edit by row number) catch a projection
    # evaluated over only the kept rows or the page; 200,000 rows run over every thread.
    count = 200_000
    content = "id,grp,price,label\n" + "".join(
        f"{count - i},{i * 3 % 7},{i // 7 % 10},row{i}\n" for i in range(count)
    )
    view, truth = cached_view_and_truth(client, tmp_path, "ties.csv", content, count)
    columns = view["columns"]
    assert columns == ["id", "grp", "price", "label"]
    formula = mutation_sql(view["sql"], columns, 4, '"price" * 2', "p2")
    stacked = replacement_sql(formula, [*columns, "p2"], "label", 'upper("label")')
    window = mutation_sql(view["sql"], columns, 4, '"price" - avg("price") OVER ()', "spread")
    # Row 12 is the source's 12th row: group 5, price 1, now the group's highest price.
    edited = cell_edit_sql(view["sql"], columns, 12, "price", "50")
    cases = [
        # (View SQL, request, the same View over `src` keeping `pos` last)
        (formula, {"dedupe_columns": ["grp"], "sorts": [by("p2", "desc")]},
         'SELECT id, grp, price, label, price * 2 AS p2, pos FROM src'),
        (formula, {"dedupe_columns": ["p2"], "sorts": [by("grp", "asc")]},
         'SELECT id, grp, price, label, price * 2 AS p2, pos FROM src'),
        (formula, {"dedupe_columns": ["grp"], "sorts": [by("p2", "desc")],
                   "filters": [{"column": "p2", "operator": "<", "value": 10}]},
         'SELECT id, grp, price, label, price * 2 AS p2, pos FROM src WHERE p2 < 10'),
        (stacked, {"dedupe_columns": ["grp"], "sorts": [by("p2", "desc")]},
         'SELECT id, grp, price, upper(label) AS label, price * 2 AS p2, pos FROM src'),
        (window, {"dedupe_columns": ["grp"], "sorts": [by("spread", "desc")]},
         'SELECT id, grp, price, label, price - avg(price) OVER () AS spread, pos FROM src'),
        (window, {"dedupe_columns": ["label"], "sorts": [by("spread", "asc")], "page": 3, "page_size": 50},
         'SELECT id, grp, price, label, price - avg(price) OVER () AS spread, pos FROM src'),
        (edited, {"dedupe_columns": ["grp"], "sorts": [by("price", "desc")]},
         'SELECT id, grp, CASE WHEN pos = 11 THEN 50 ELSE price END AS price, label, pos FROM src'),
    ]
    for sql, request, expected_view in cases:
        expected = first_rows(truth, expected_view, request)
        assert expected, expected_view
        response = client.post(f"/api/nodes/{view['node_id']}/sql", json={"sql": sql, **request})
        assert response.status_code == 200, response.text
        assert response.json()["rows"] == expected, (request, expected_view)

    # A volatile formula has no answer to compare; it still loads.
    volatile = mutation_sql(view["sql"], columns, 4, "random()", "r")
    response = client.post(f"/api/nodes/{view['node_id']}/sql", json={
        "sql": volatile, "dedupe_columns": ["grp"], "sorts": [by("price", "desc")],
    })
    assert response.status_code == 200, response.text
    assert len(response.json()["rows"]) == 7


def literal_rows(count=20_000):
    """`count` rows: `id` counts down, 7 groups, `qty` from 0 to 99, a name and a day."""
    return "id,grp,qty,name,d\n" + "".join(
        f"{count - i},{i * 3 % 7},{i % 100},name{i:05d},2024-01-{i % 28 + 1:02d}\n" for i in range(count)
    )


def pages_on_both_paths(client, view, sql, request, accept="application/json"):
    """The page of `sql` as sent, and of the same SQL wrapped so the server takes its generic path."""
    responses = [
        client.post(f"/api/nodes/{view['node_id']}/sql", json={"sql": item, **request}, headers={"Accept": accept})
        for item in (sql, f"SELECT * FROM ({sql}) AS generic_check")
    ]
    for response in responses:
        assert response.status_code == 200, response.text
    return responses


def picked(rows, keys):
    return [{key: row[key] for key in keys} for row in rows]


def test_deduped_changed_view_keeps_scientific_literals_double(client, tmp_path):
    # `1e-3` and `1e3` are DOUBLE literals. A deduped View that reads the columnar cache must keep
    # them DOUBLE: re-rendered as `0.001` and `1000.0` they turn the column into a DECIMAL, which the
    # grid reads as unscaled integers (99 for 0.099). Type and values must match the generic path.
    count = 20_000
    view, truth = cached_view_and_truth(client, tmp_path, "literals.csv", literal_rows(count), count)
    columns = view["columns"]
    assert columns == ["id", "grp", "qty", "name", "d"]
    milli = mutation_sql(view["sql"], columns, 3, '"qty" * 1e-3', "m")
    sql = mutation_sql(milli, [*columns[:3], "m", *columns[3:]], 4, '"qty" * 1e3', "k")
    request = {"dedupe_columns": ["grp"], "sorts": [by("qty", "desc")]}
    keys = ["id", "grp", "qty", "m", "k"]
    expected = first_rows(truth, "SELECT id, grp, qty, qty * 1e-3 AS m, qty * 1e3 AS k, pos FROM src", request)
    assert len(expected) == 7 and expected[0]["m"] == 99 * 1e-3

    page, generic = (response.json() for response in pages_on_both_paths(client, view, sql, request))
    assert page["columns"] == generic["columns"]
    assert page["rows"] == generic["rows"]
    assert picked(page["rows"], keys) == expected

    import pyarrow as pa

    page, generic = (
        pa.ipc.open_stream(response.content).read_all()
        for response in pages_on_both_paths(client, view, sql, request, backend_app.ARROW_MEDIA_TYPE)
    )
    assert [(field.name, field.type) for field in page.schema] == [(field.name, field.type) for field in generic.schema]
    assert pa.types.is_float64(page.schema.field("m").type), page.schema
    assert pa.types.is_float64(page.schema.field("k").type), page.schema
    assert page.select(keys).to_pylist() == expected


def test_deduped_changed_view_filters_a_formula_alike_on_page_stats_and_export(client, tmp_path):
    # DuckDB computes `36 * 1e-3` as the DOUBLE 0.036000000000000004, so `m = 0.036` keeps no row,
    # while a range around it keeps one row per group. The page, the column's stats and the display
    # SQL that export runs must keep the same rows as the generic path and DuckDB itself.
    count = 20_000
    view, truth = cached_view_and_truth(client, tmp_path, "filtered.csv", literal_rows(count), count)
    sql = mutation_sql(view["sql"], view["columns"], 3, '"qty" * 1e-3', "m")
    keys = ["id", "grp", "qty", "m"]

    def m(operator, value):
        return {"column": "m", "operator": operator, "value": value}

    for filters, where, kept in [
        ([m("=", 0.036)], "m = 0.036", 0),
        ([m(">", 0.0355), m("<", 0.0365)], "m > 0.0355 AND m < 0.0365", 7),
    ]:
        request = {"dedupe_columns": ["grp"], "sorts": [by("qty", "desc")], "filters": filters}
        expected = first_rows(truth, f"SELECT * FROM (SELECT id, grp, qty, qty * 1e-3 AS m, pos FROM src) WHERE {where}", request)
        assert len(expected) == kept

        page, generic = (response.json() for response in pages_on_both_paths(client, view, sql, request))
        assert picked(page["rows"], keys) == picked(generic["rows"], keys) == expected, where
        assert page["total_rows"] == generic["total_rows"] == kept, where

        stats = [
            client.post(f"/api/nodes/{view['node_id']}/sql/columns/m/stats", json={"sql": item, **request})
            for item in (sql, f"SELECT * FROM ({sql}) AS generic_check")
        ]
        for response in stats:
            assert response.status_code == 200, response.text
        summary = [{key: response.json().get(key) for key in ("row_count", "min", "max")} for response in stats]
        assert summary[0] == summary[1], where
        assert summary[0]["row_count"] == kept, where

        sheet = {"node_id": view["node_id"], "name": "Kept", "sql": page["sql"]}
        export = client.post("/api/exports", json={"format": "json", "filename": "kept", "sheets": [sheet]})
        assert export.status_code == 200, export.text
        assert picked(json.loads(export.text), keys) == expected, where


@pytest.mark.parametrize("expression", ['CAST("name" AS VARCHAR(3))', '"d" + INTERVAL 1 DAY'])
def test_deduped_changed_view_keeps_unaliased_expression_names(client, tmp_path, expression):
    # Hand-written SQL may leave an expression unaliased, and DuckDB names the column after its text.
    # A deduped View that reads the columnar cache must keep those names and answer like the
    # generic path, not rename `VARCHAR(3)` to `VARCHAR` or rewrite the INTERVAL and fail with 422.
    count = 20_000
    view, truth = cached_view_and_truth(client, tmp_path, "unaliased.csv", literal_rows(count), count)
    request = {"dedupe_columns": ["grp"], "sorts": [by("qty", "desc")]}
    sql = f'SELECT "id", "grp", "qty", {expression} FROM (\n{view["sql"]}\n) AS mutation_source'
    expected = first_rows(truth, f'SELECT "id", "grp", "qty", {expression}, pos FROM src', request)
    assert len(expected) == 7

    page, generic = (response.json() for response in pages_on_both_paths(client, view, sql, request))
    assert page["columns"] == generic["columns"]
    assert page["rows"] == generic["rows"]
    assert [column["name"] for column in page["columns"]] == list(expected[0])
    assert [row["id"] for row in page["rows"]] == [row["id"] for row in expected]


def test_deduped_stats_keep_the_rows_the_sorted_page_shows(client):
    # Stats see the rows the page keeps: the sort's first row per group, NULLs last under DESC.
    node = upload(client, "kept.csv", b"group,score\na,1\na,\na,3\nb,2\nb,4\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'kept')['id']}"
    request = {"dedupe_columns": ["group"], "sorts": [{"column": "score", "direction": "desc"}]}

    page = client.post(base + "/query", json={**request, "page_size": 10})
    assert page.status_code == 200, page.text
    assert page.json()["rows"] == [{"group": "b", "score": 4}, {"group": "a", "score": 3}]
    assert page.json()["total_rows"] == 2

    stats = client.post(base + "/columns/score/stats", json=request)
    assert stats.status_code == 200, stats.text
    body = stats.json()
    assert (body["row_count"], body["null_count"], body["min"], body["max"]) == (2, 0, 3, 4)


def test_stats_invalid_filter_value_returns_422(tmp_path):
    with make_client(tmp_path, raise_server_exceptions=False) as stats_client:
        node = upload(stats_client, "values.csv", b"value\n1\n2\n")
        base = f"/api/nodes/{node['id']}/datasets/{dataset(stats_client, node, 'values')['id']}"
        response = stats_client.post(base + "/columns/value/stats", json={
            "filters": [{"column": "value", "operator": ">", "value": "not-a-number"}],
        })
    assert response.status_code == 422


@pytest.mark.parametrize("sql_mode", [False, True])
@pytest.mark.python_only
def test_stats_cache_reuses_profiles_and_keys_row_selection(client, sql_mode):
    node = upload(client, "cached.csv", b"group,value,other\na,1,10\na,2,20\nb,3,30\n")
    base = f"/api/nodes/{node['id']}"
    base += "/sql" if sql_mode else f"/datasets/{dataset(client, node, 'cached')['id']}"
    body = {"sql": "SELECT * FROM cached"} if sql_mode else {}
    url = base + "/columns/value/stats"
    with patch.object(backend_app, "profile_kind", wraps=backend_app.profile_kind) as compute:
        first = client.post(url, json=body)
        assert first.status_code == 200, first.text
        repeat = client.post(url, json={**body, "page": 2, "page_size": 1, "sorts": [{"column": "value", "direction": "desc"}]})
        assert repeat.json() == first.json()
        if not sql_mode:
            assert client.get(url).json() == first.json()
        assert compute.call_count == 1
        filtered = {**body, "filters": [{"column": "value", "operator": ">", "value": 1}]}
        assert client.post(url, json=filtered).json()["row_count"] == 2
        assert client.post(url, json=filtered).json()["row_count"] == 2
        assert compute.call_count == 2
        filtered["filters"][0]["value"] = 2
        assert client.post(url, json=filtered).json()["row_count"] == 1
        assert client.post(url, json={**body, "dedupe_columns": ["group"]}).json()["row_count"] == 2
        assert client.post(base + "/columns/other/stats", json=body).json()["min"] == 10
        assert compute.call_count == 5
        if sql_mode:
            changed = {"sql": "SELECT value * 10 AS value FROM cached"}
            assert client.post(url, json=changed).json()["min"] == 10
            assert compute.call_count == 6
        assert client.post(url, json=body).json() == first.json()
        assert client.post(base + "/columns/missing/stats", json=body).status_code == 404


@pytest.mark.python_only
def test_stats_cache_refreshes_changed_files_and_separates_nodes(client, tmp_path):
    node = upload(client, "cached.csv", b"value\n1\n2\n")
    other = upload(client, "cached.csv", b"value\n9\n")
    body = {"sql": "SELECT * FROM cached"}
    url = f"/api/nodes/{node['id']}/sql/columns/value/stats"
    with patch.object(backend_app, "profile_kind", wraps=backend_app.profile_kind) as compute:
        assert client.post(url, json=body).json()["max"] == 2
        assert client.post(url, json=body).json()["max"] == 2
        assert client.post(f"/api/nodes/{other['id']}/sql/columns/value/stats", json=body).json()["max"] == 9
        assert compute.call_count == 2
        # Same length and schema: freshness must not depend on file size alone.
        (tmp_path / "uploads" / f"{node['id']}.csv").write_bytes(b"value\n3\n4\n")
        assert client.post(url, json=body).json()["max"] == 4
        assert client.post(url, json=body).json()["max"] == 4
        assert compute.call_count == 3
        assert client.delete(f"/api/nodes/{node['id']}").status_code == 204
        assert client.post(url, json=body).status_code == 404


@pytest.mark.parametrize("sql", [
    "SELECT random() AS value",
    "SELECT current_timestamp AS value",
    "SELECT * FROM cached USING SAMPLE 1 ROWS",
    "SELECT * FROM query('SELECT ran' || 'dom() AS value')",
])
@pytest.mark.python_only
def test_stats_cache_bypasses_volatile_and_dynamic_sql(client, sql):
    node = upload(client, "cached.csv", b"value\n1\n2\n")
    url = f"/api/nodes/{node['id']}/sql/columns/value/stats"
    with patch.object(backend_app, "profile_kind", wraps=backend_app.profile_kind) as compute:
        for _ in range(2):
            response = client.post(url, json={"sql": sql})
            assert response.status_code == 200, response.text
        assert compute.call_count == 2


@pytest.mark.parametrize("definition, sql", [
    ("CREATE VIEW readings AS SELECT random() AS value", "SELECT * FROM readings"),
    ("CREATE MACRO reading() AS random()", "SELECT reading() AS value"),
])
@pytest.mark.python_only
def test_stats_cache_bypasses_stored_views_and_macros(client, tmp_path, definition, sql):
    db = tmp_path / "volatile.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute(definition)
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    url = f"/api/nodes/{node['id']}/sql/columns/value/stats"
    with patch.object(backend_app, "profile_kind", wraps=backend_app.profile_kind) as compute:
        for _ in range(2):
            response = client.post(url, json={"sql": sql})
            assert response.status_code == 200, response.text
        assert compute.call_count == 2


@pytest.mark.python_only
def test_stats_cache_refreshes_rebuilt_project_workspace(client):
    project = create_project(client, "Profiles")
    project_upload(client, project, "cached.csv", b"value\n1\n2\n")
    views_url = f"/api/projects/{project['id']}/views"
    view = client.get(views_url).json()[0]
    url = f"/api/nodes/{project['node_id']}/sql/columns/value/stats"
    with patch.object(backend_app, "profile_kind", wraps=backend_app.profile_kind) as compute:
        for _ in range(2):
            assert client.post(url, json={"sql": view["sql"]}).json()["max"] == 2
        assert compute.call_count == 1
        project_upload(client, project, "another.csv", b"value\n9\n")
        assert client.get(views_url).status_code == 200
        assert client.post(url, json={"sql": view["sql"]}).json()["max"] == 2
        assert compute.call_count == 2


@pytest.mark.python_only
def test_stats_cache_bypasses_direct_file_scans(client, tmp_path):
    node = upload(client, "cached.csv", b"value\n1\n")
    external = tmp_path / "uploads" / "external.csv"
    external.write_bytes(b"value\n2\n")
    url = f"/api/nodes/{node['id']}/sql/columns/value/stats"
    body = {"sql": f"SELECT * FROM '{external}'"}
    with patch.object(backend_app, "profile_kind", wraps=backend_app.profile_kind) as compute:
        assert client.post(url, json=body).json()["max"] == 2
        external.write_bytes(b"value\n3\n")
        assert client.post(url, json=body).json()["max"] == 3
        assert compute.call_count == 2


@pytest.mark.python_only
def test_stats_cache_evicts_least_recent_profile(client):
    node = upload(client, "cached.csv", b"value\n1\n")
    url = f"/api/nodes/{node['id']}/sql/columns/value/stats"
    with patch.object(backend_app, "profile_kind", wraps=backend_app.profile_kind) as compute:
        for value in range(128):
            assert client.post(url, json={"sql": f"SELECT {value} AS value"}).json()["min"] == value
        assert compute.call_count == 128
        for value in (0, 128, 0, 1):
            assert client.post(url, json={"sql": f"SELECT {value} AS value"}).json()["min"] == value
        assert compute.call_count == 130


def test_join_workspace_same_node_composite_cardinality(client, tmp_path):
    db = tmp_path / "same-source.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("""
            CREATE TABLE left_items(region INTEGER, code VARCHAR, value VARCHAR);
            INSERT INTO left_items VALUES (1, 'a', 'la'), (1, 'b', 'lb'), (2, 'a', 'lc'), (NULL, 'a', 'null');
            CREATE TABLE right_items(region INTEGER, code VARCHAR, value VARCHAR);
            INSERT INTO right_items VALUES (1, 'a', 'ra'), (1, 'a', 'rb'), (1, 'b', 'rc'), (3, 'z', 'rd');
        """)
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    left = dataset(client, node, "left_items")
    right = dataset(client, node, "right_items")

    response = client.post("/api/join-workspaces", json=join_payload(
        node, left, node, right, ["region", "code"], ["region", "code"],
    ))

    assert response.status_code == 200, response.text
    assert response.json() == {
        "node_id": node["id"],
        "left": {"schema": "main", "name": "left_items"},
        "right": {"schema": "main", "name": "right_items"},
        "left_rows": 4,
        "right_rows": 4,
        "output_rows": 3,
        "relationship": "one_to_many",
        "cartesian_risk": False,
    }


def test_cross_node_join_workspace_is_queryable_by_sql_and_profile_routes(client, tmp_path):
    left_node = upload(client, "people.csv", b"id,name\n1,Ada\n2,Bob\n4,Dana\n")
    db = tmp_path / "groups.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE TABLE groups AS SELECT * FROM (VALUES (1, 'admin'), (2, 'staff'), (3, 'guest')) t(id, category)")
    right_node = client.post("/api/nodes/attach", json={"path": str(db)}).json()

    response = client.post("/api/join-workspaces", json=join_payload(
        left_node, dataset(client, left_node, "people"),
        right_node, dataset(client, right_node, "groups"), ["id"], ["id"],
    ))

    assert response.status_code == 200, response.text
    body = response.json()
    assert body == {
        "node_id": body["node_id"],
        "left": {"schema": "left_source", "name": "people"},
        "right": {"schema": "right_source", "name": "groups"},
        "left_rows": 3,
        "right_rows": 3,
        "output_rows": 2,
        "relationship": "one_to_one",
        "cartesian_risk": False,
    }
    assert body["node_id"] not in {left_node["id"], right_node["id"]}
    sql = (
        'SELECT l.name, r.category FROM "left_source"."people" l '
        'JOIN "right_source"."groups" r ON l.id = r.id ORDER BY l.id'
    )
    query = client.post(f"/api/nodes/{body['node_id']}/sql", json={"sql": sql})
    assert query.status_code == 200, query.text
    assert query.json()["rows"] == [
        {"name": "Ada", "category": "admin"},
        {"name": "Bob", "category": "staff"},
    ]
    values = client.post(
        f"/api/nodes/{body['node_id']}/sql/columns/category/values", json={"sql": sql},
    )
    assert values.status_code == 200, values.text
    assert values.json()["values"] == [
        {"value": "admin", "count": 1}, {"value": "staff", "count": 1},
    ]
    stats = client.post(
        f"/api/nodes/{body['node_id']}/sql/columns/name/stats", json={"sql": sql},
    )
    assert stats.status_code == 200, stats.text
    assert stats.json()["row_count"] == 2


def test_join_workspace_empty_keys_previews_cartesian_product(client):
    left_node = upload(client, "left.csv", b"id\n1\n2\n")
    right_node = upload(client, "right.csv", b"id\n1\n2\n3\n")
    response = client.post("/api/join-workspaces", json=join_payload(
        left_node, dataset(client, left_node, "left"),
        right_node, dataset(client, right_node, "right"), [], [],
    ))

    assert response.status_code == 200, response.text
    assert response.json()["left_rows"] == 2
    assert response.json()["right_rows"] == 3
    assert response.json()["output_rows"] == 6
    assert response.json()["relationship"] == "cartesian"
    assert response.json()["cartesian_risk"] is True


def test_join_workspace_marks_many_to_many_risk(client, tmp_path):
    db = tmp_path / "many.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("""
            CREATE TABLE left_items AS SELECT * FROM (VALUES (1), (1), (2)) t(id);
            CREATE TABLE right_items AS SELECT * FROM (VALUES (1), (1), (3)) t(id);
        """)
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    response = client.post("/api/join-workspaces", json=join_payload(
        node, dataset(client, node, "left_items"),
        node, dataset(client, node, "right_items"), ["id"], ["id"],
    ))

    assert response.status_code == 200, response.text
    assert response.json()["output_rows"] == 4
    assert response.json()["relationship"] == "many_to_many"
    assert response.json()["cartesian_risk"] is True


def test_join_workspace_rejects_invalid_references_and_keys(client):
    node = upload(client, "items.csv", b"id,kind\n1,a\n")
    item = dataset(client, node, "items")
    valid = join_payload(node, item, node, item, ["id"], ["id"])
    invalid = [
        ({**valid, "left_keys": ["id", "kind"]}, 422),
        ({**valid, "left_keys": ["id", "id"], "right_keys": ["id", "id"]}, 422),
        ({**valid, "left_keys": ["missing"]}, 422),
        ({**valid, "left": {**valid["left"], "dataset": "missing"}}, 404),
        ({**valid, "right": {**valid["right"], "node_id": "missing"}}, 404),
    ]

    for payload, status in invalid:
        response = client.post("/api/join-workspaces", json=payload)
        assert response.status_code == status, response.text


@pytest.mark.python_only
def test_cross_node_join_workspace_replaces_previous_without_listing_it(client):
    first = upload(client, "first.csv", b"id\n1\n")
    second = upload(client, "second.csv", b"id\n1\n")
    third = upload(client, "third.csv", b"id\n1\n")
    first_workspace = client.post("/api/join-workspaces", json=join_payload(
        first, dataset(client, first, "first"),
        second, dataset(client, second, "second"), ["id"], ["id"],
    )).json()["node_id"]
    second_response = client.post("/api/join-workspaces", json=join_payload(
        first, dataset(client, first, "first"),
        third, dataset(client, third, "third"), ["id"], ["id"],
    ))

    assert second_response.status_code == 200, second_response.text
    second_workspace = second_response.json()["node_id"]
    assert second_workspace != first_workspace
    assert client.post(f"/api/nodes/{first_workspace}/sql", json={"sql": "SELECT 1"}).status_code == 404
    assert client.post(
        f"/api/nodes/{second_workspace}/sql",
        json={"sql": 'SELECT count(*) AS n FROM "left_source"."first"'},
    ).json()["rows"] == [{"n": 1}]
    workspace_dataset = dataset(client, {"id": second_workspace}, "first", "left_source")
    assert client.post("/api/join-workspaces", json=join_payload(
        {"id": second_workspace}, workspace_dataset,
        third, dataset(client, third, "third"), ["id"], ["id"],
    )).status_code == 404
    assert {node["id"] for node in client.get("/api/nodes").json()} == {
        first["id"], second["id"], third["id"],
    }


@pytest.mark.rust_only
def test_cross_node_join_workspaces_stay_open_until_evicted(client):
    left = upload(client, "left.csv", b"id\n1\n2\n")
    right = upload(client, "right.csv", b"id\n1\n")

    def join():
        response = client.post("/api/join-workspaces", json=join_payload(
            left, dataset(client, left, "left"),
            right, dataset(client, right, "right"), ["id"], ["id"],
        ))
        assert response.status_code == 200, response.text
        return response.json()["node_id"]

    def query(workspace):
        return client.post(
            f"/api/nodes/{workspace}/sql",
            json={"sql": 'SELECT count(*) AS n FROM "left_source"."left"'},
        )

    first, second = join(), join()
    assert first != second
    assert query(first).json()["rows"] == [{"n": 2}]
    assert query(second).json()["rows"] == [{"n": 2}]
    later = [join() for _ in range(3)]
    assert query(first).status_code == 404
    assert all(query(workspace).status_code == 200 for workspace in [second, *later])
    assert {node["id"] for node in client.get("/api/nodes").json()} == {left["id"], right["id"]}


def create_project(client, name):
    response = client.post("/api/projects", json={"name": name})
    assert response.status_code == 201, response.text
    return response.json()


def project_upload(client, project, name, content):
    response = client.post(
        f"/api/projects/{project['id']}/sources/upload",
        files={"file": (name, content)},
    )
    assert response.status_code == 201, response.text
    return response.json()


@pytest.mark.python_only
def test_project_source_api_layers_mount_only_the_requested_source(tmp_path, monkeypatch):
    original_connect = duckdb.connect
    connections = []
    workbook = tmp_path / "third.xlsx"
    with original_connect() as con:
        con.execute("INSTALL excel; LOAD excel")
        con.execute("COPY (SELECT 3 AS value) TO ? (FORMAT xlsx, HEADER true, SHEET 'Third')", [str(workbook)])

    def recording_connect(*args, **kwargs):
        connections.append(original_connect(*args, **kwargs))
        return connections[-1]

    monkeypatch.setattr(backend_app.duckdb, "connect", recording_connect)
    with make_client(tmp_path) as client:
        project = create_project(client, "Layered")
        other = create_project(client, "Other")
        first = project_upload(client, project, "first.csv", b"value\n1\n")
        second = project_upload(client, project, "second.csv", b"value\n2\n")
        preview = client.post(
            f"/api/projects/{project['id']}/sources/upload",
            files={"file": ("third.xlsx", workbook.read_bytes())},
        ).json()
        assert preview == {
            "id": preview["id"], "name": "third.xlsx", "kind": "workbook",
            "sheets": ["Third"], "project_id": project["id"],
        }
        third = client.post(
            f"/api/projects/{project['id']}/sources/upload/{preview['id']}/confirm",
            json={"sheets": ["Third"]},
        ).json()
        assert third == {
            "id": third["id"], "name": "third.xlsx", "kind": "upload", "project_id": project["id"],
        }
        assert first == {
            "id": first["id"], "name": "first.csv", "kind": "upload", "project_id": project["id"],
        }

        source_connections = len(connections)
        assert client.get(f"/api/projects/{project['id']}/sources").json() == [
            {"id": first["id"], "name": "first.csv"},
            {"id": second["id"], "name": "second.csv"},
            {"id": third["id"], "name": "third.xlsx"},
        ]
        assert len(connections) == source_connections

        detail = client.get(f"/api/projects/{project['id']}/sources/{first['id']}")
        assert detail.status_code == 200, detail.text
        detail = detail.json()
        assert detail == {
            "id": first["id"], "name": "first.csv", "kind": "upload", "project_id": project["id"],
            "views": detail["views"],
        }
        assert len(connections) == source_connections + 1
        assert len(detail["views"]) == 1
        assert detail["views"][0]["source_id"] == first["id"]
        catalog = client.post(
            f"/api/nodes/{project['node_id']}/sql",
            json={"sql": "SELECT view_name FROM duckdb_views() WHERE schema_name LIKE 'source_%' ORDER BY view_name"},
        )
        assert catalog.status_code == 200, catalog.text
        assert catalog.json()["rows"] == [{"view_name": "first"}]

        third_detail = client.get(f"/api/projects/{project['id']}/sources/{third['id']}").json()
        assert [view["name"] for view in third_detail["views"]] == ["Third"]
        assert client.post(
            f"/api/nodes/{project['node_id']}/sql", json={"sql": third_detail["views"][0]["sql"]},
        ).json()["rows"] == [{"value": 3}]
        assert [view["name"] for view in client.get(f"/api/projects/{project['id']}/views").json()] == [
            "first", "second", "Third",
        ]

        expected_path = str((tmp_path / "uploads" / f"{first['id']}.csv").resolve())
        assert client.get(f"/api/projects/{project['id']}/sources/{first['id']}/path").json() == {
            "path": expected_path,
        }
        assert client.get(f"/api/projects/{other['id']}/sources/{first['id']}").status_code == 404
        assert client.get(f"/api/projects/{other['id']}/sources/{first['id']}/path").status_code == 404


@pytest.mark.skeleton
def test_projects_persist_with_stable_workspace_ids(tmp_path):
    with make_client(tmp_path) as client:
        project = create_project(client, "  Sales  ")
        assert project == {
            "id": project["id"], "name": "Sales",
            "node_id": f"project_{project['id']}", "source_count": 0,
        }
        assert client.get("/api/projects").json() == [
            {"id": "default", "name": "Default", "node_id": "project_default", "source_count": 0},
            project,
        ]

    with make_client(tmp_path) as restarted:
        assert restarted.get("/api/projects").json()[1] == project


@pytest.mark.skeleton
def test_legacy_sources_are_visible_in_default_project_without_registry_migration(tmp_path):
    source = tmp_path / "uploads" / "legacy.csv"
    source.parent.mkdir()
    source.write_bytes(b"value\n1\n")
    stored = {"id": "legacy", "name": "legacy.csv", "kind": "upload", "source": str(source)}
    (tmp_path / "registry.json").write_text(json.dumps([stored]))

    with make_client(tmp_path) as client:
        assert client.get("/api/projects").json()[0]["source_count"] == 1
        assert client.get("/api/projects/default/sources").json() == [{"id": "legacy", "name": "legacy.csv"}]
        assert client.get("/api/nodes").json() == [stored]

    assert json.loads((tmp_path / "registry.json").read_text()) == [stored]


@pytest.mark.skeleton
def test_project_sources_are_isolated_and_base_views_execute_in_project_workspace(tmp_path):
    with make_client(tmp_path) as client:
        first = create_project(client, "First")
        second = create_project(client, "Second")
        source = project_upload(client, first, "people.csv", b"id,name\n1,Ada\n2,Bob\n")

        assert source["project_id"] == first["id"]
        assert client.get(f"/api/projects/{first['id']}/sources").json() == [
            {"id": source["id"], "name": "people.csv"},
        ]
        assert client.get(f"/api/projects/{second['id']}/sources").json() == []
        views = client.get(f"/api/projects/{first['id']}/views").json()
        assert views == [{
            "id": views[0]["id"],
            "project_id": first["id"],
            "source_id": source["id"],
            "source_name": "people.csv",
            "node_id": first["node_id"],
            "name": "people",
            "schema": "main",
            "type": "VIEW",
            "columns": ["id", "name"],
            "sql": views[0]["sql"],
        }]
        query = client.post(f"/api/nodes/{first['node_id']}/sql", json={"sql": views[0]["sql"]})
        assert query.status_code == 200, query.text
        assert query.json()["rows"] == [{"id": 1, "name": "Ada"}, {"id": 2, "name": "Bob"}]
        assert client.get(f"/api/projects/{second['id']}/views").json() == []

    persisted = json.loads((tmp_path / "registry.json").read_text())
    assert persisted == [{
        **source,
        "source": str(tmp_path / "uploads" / f"{source['id']}.csv"),
        "dataset_name": "people",
    }]
    with make_client(tmp_path) as restarted:
        assert restarted.get(f"/api/projects/{first['id']}/views").json() == views


@pytest.mark.python_only
def test_project_sql_requests_serialize_shared_workspace(tmp_path, monkeypatch):
    original_connect = duckdb.connect
    armed = threading.Event()
    executing = threading.Lock()
    first_execute = threading.Event()
    second_started = threading.Event()
    overlap = threading.Event()
    release = threading.Event()

    # ponytail: deterministic shared-result-state race without a production test hook.
    class CoordinatedConnection:
        def __init__(self, con):
            self.con = con

        def __getattr__(self, name):
            return getattr(self.con, name)

        def execute(self, *args, **kwargs):
            if not armed.is_set():
                return self.con.execute(*args, **kwargs)
            if not executing.acquire(blocking=False):
                overlap.set()
                release.wait(2)
                raise RuntimeError("shared DuckDB connection used concurrently")
            try:
                if not first_execute.is_set():
                    first_execute.set()
                    assert release.wait(3)
                return self.con.execute(*args, **kwargs)
            finally:
                executing.release()

    monkeypatch.setattr(
        backend_app.duckdb,
        "connect",
        lambda *args, **kwargs: CoordinatedConnection(original_connect(*args, **kwargs)),
    )
    with make_client(tmp_path, raise_server_exceptions=False) as client:
        project = create_project(client, "Concurrent")
        project_upload(client, project, "values.csv", b"value\n0\n")
        client.get(f"/api/projects/{project['id']}/views").raise_for_status()
        armed.set()
        url = f"/api/nodes/{project['node_id']}/sql"

        def request(value):
            if value == 2:
                second_started.set()
            return client.post(url, json={"sql": f"SELECT {value} AS value"})

        with ThreadPoolExecutor(max_workers=2) as executor:
            first = executor.submit(request, 1)
            assert first_execute.wait(2)
            second = executor.submit(request, 2)
            assert second_started.wait(2)
            try:
                overlap.wait(1)
            finally:
                release.set()
            responses = [first.result(timeout=5), second.result(timeout=5)]

    assert not overlap.is_set()
    assert [(response.status_code, response.json()["rows"]) for response in responses] == [
        (200, [{"value": 1}]), (200, [{"value": 2}]),
    ]


def test_join_preview_accepts_arbitrary_sql_views_only_in_one_project_workspace(client):
    project = create_project(client, "Analysis")
    project_upload(client, project, "people.csv", b"id,name\n1,Ada\n2,Bob\n3,Cyd\n")
    project_upload(client, project, "orders.csv", b"person_id,amount\n1,10\n1,20\n2,5\n")
    people, orders = client.get(f"/api/projects/{project['id']}/views").json()
    aggregate = f"SELECT person_id AS id, sum(amount) AS total FROM ({orders['sql']}) orders GROUP BY person_id"
    payload = {
        "left": {"node_id": project["node_id"], "sql": people["sql"], "name": "People"},
        "right": {"node_id": project["node_id"], "sql": aggregate, "name": "Order totals"},
        "left_keys": ["id"],
        "right_keys": ["id"],
    }

    response = client.post("/api/join-workspaces", json=payload)
    assert response.status_code == 200, response.text
    assert response.json() == {
        "node_id": project["node_id"],
        "left": {"name": "People", "sql": people["sql"]},
        "right": {"name": "Order totals", "sql": aggregate},
        "left_rows": 3,
        "right_rows": 2,
        "output_rows": 2,
        "relationship": "one_to_one",
        "cartesian_risk": False,
    }

    malformed = {**payload, "left": {**payload["left"], "dataset": people["id"]}}
    assert client.post("/api/join-workspaces", json=malformed).status_code == 422
    malformed = {**payload, "left": {"node_id": project["node_id"]}}
    assert client.post("/api/join-workspaces", json=malformed).status_code == 422

    other = create_project(client, "Other")
    project_upload(client, other, "other.csv", b"id\n1\n")
    other_view = client.get(f"/api/projects/{other['id']}/views").json()[0]
    cross_workspace = {
        **payload,
        "right": {"node_id": other["node_id"], "sql": other_view["sql"], "name": "Other"},
    }
    assert client.post("/api/join-workspaces", json=cross_workspace).status_code == 422


def test_project_workspace_exposes_every_attached_database_relation(client, tmp_path):
    database = tmp_path / "source.duckdb"
    with duckdb.connect(str(database)) as con:
        con.execute("CREATE TABLE first AS SELECT 1 AS value")
        con.execute("CREATE SCHEMA extra")
        con.execute("CREATE TABLE extra.second AS SELECT 2 AS value")
    project = create_project(client, "Database")
    response = client.post(f"/api/projects/{project['id']}/sources/attach", json={"path": str(database)})
    assert response.status_code == 201, response.text
    attached = response.json()
    assert attached == {
        "id": attached["id"], "name": "source.duckdb", "kind": "attached", "project_id": project["id"],
    }

    views = client.get(f"/api/projects/{project['id']}/views").json()
    assert [(view["schema"], view["name"]) for view in views] == [("extra", "second"), ("main", "first")]
    assert [
        client.post(f"/api/nodes/{project['node_id']}/sql", json={"sql": view["sql"]}).json()["rows"]
        for view in views
    ] == [[{"value": 2}], [{"value": 1}]]


def test_project_workspace_blocks_other_project_files_without_breaking_registered_views(client):
    first = create_project(client, "First")
    second = create_project(client, "Second")
    project_upload(client, first, "first.csv", b"value\n1\n")
    private = project_upload(client, second, "private.csv", b"secret\nnope\n")
    view = client.get(f"/api/projects/{first['id']}/views").json()[0]
    url = f"/api/nodes/{first['node_id']}/sql"

    assert client.post(url, json={"sql": view["sql"]}).json()["rows"] == [{"value": 1}]
    source = client.get(f"/api/projects/{second['id']}/sources/{private['id']}/path").json()["path"].replace("'", "''")
    response = client.post(url, json={"sql": f"SELECT * FROM read_csv_auto('{source}')"})
    assert response.status_code == 422, response.text
    assert client.post(url, json={"sql": view["sql"]}).json()["rows"] == [{"value": 1}]


def test_project_owned_sources_cannot_use_legacy_node_routes(client):
    project = create_project(client, "Private")
    source = project_upload(client, project, "private.csv", b"value\n1\n")
    view = client.get(f"/api/projects/{project['id']}/views").json()[0]

    assert source["id"] not in {node["id"] for node in client.get("/api/nodes").json()}
    assert client.get(f"/api/nodes/{source['id']}/datasets").status_code == 404
    assert client.post(f"/api/nodes/{source['id']}/sql", json={"sql": "SELECT 1"}).status_code == 404
    assert client.post("/api/exports", json={
        "format": "csv", "sheets": [export_sheet(source, "Private", "SELECT 1")],
    }).status_code == 404
    assert client.delete(f"/api/nodes/{source['id']}").status_code == 404
    assert client.get(f"/api/projects/{project['id']}/sources").json() == [
        {"id": source["id"], "name": "private.csv"},
    ]
    assert client.post(
        f"/api/nodes/{project['node_id']}/sql", json={"sql": view["sql"]},
    ).json()["rows"] == [{"value": 1}]


def test_project_owned_sources_cannot_join_through_dataset_references(client):
    first = create_project(client, "First")
    second = create_project(client, "Second")
    first_source = project_upload(client, first, "first.csv", b"id\n1\n")
    second_source = project_upload(client, second, "second.csv", b"id\n1\n")
    first_view = client.get(f"/api/projects/{first['id']}/views").json()[0]
    second_view = client.get(f"/api/projects/{second['id']}/views").json()[0]
    first_dataset = json.loads(base64.urlsafe_b64decode(first_view["id"] + "=="))[-1]
    second_dataset = json.loads(base64.urlsafe_b64decode(second_view["id"] + "=="))[-1]

    response = client.post("/api/join-workspaces", json={
        "left": {"node_id": first_source["id"], "dataset": first_dataset},
        "right": {"node_id": second_source["id"], "dataset": second_dataset},
        "left_keys": ["id"], "right_keys": ["id"],
    })
    assert response.status_code == 404, response.text


@pytest.mark.skeleton
def test_project_workspace_invalidation_keeps_inflight_query_and_refreshes_membership(client):
    project = create_project(client, "Changing")
    first = project_upload(client, project, "first.csv", b"value\n1\n")
    first_view = client.get(f"/api/projects/{project['id']}/views").json()[0]
    url = f"/api/nodes/{project['node_id']}/sql"
    slow_sql = f"SELECT sum(sin(i + value)) AS n FROM ({first_view['sql']}) source, range(100000000) t(i)"

    with ThreadPoolExecutor(max_workers=1) as executor:
        inflight = executor.submit(client.post, url, json={"sql": slow_sql})
        time.sleep(0.1)
        assert not inflight.done()
        second = project_upload(client, project, "second.csv", b"value\n2\n")
        response = inflight.result(timeout=10)

    assert response.status_code == 200, response.text
    views = client.get(f"/api/projects/{project['id']}/views").json()
    assert {view["source_id"] for view in views} == {first["id"], second["id"]}
    assert client.delete(f"/api/projects/{project['id']}/sources/{first['id']}").status_code == 204
    views = client.get(f"/api/projects/{project['id']}/views").json()
    assert [view["source_id"] for view in views] == [second["id"]]
    assert client.post(url, json={"sql": views[0]["sql"]}).json()["rows"] == [{"value": 2}]


def test_find_cell_searches_whole_view_literal_values_and_wraps(client):
    node = upload(client, "search.csv", b"id,note,extra\n" + b"".join(f"{i},{'100% O' + chr(39) + 'Brien' if i in (2, 1100) else 'plain'},other\n".encode() for i in range(1205)))
    endpoint = f"/api/nodes/{node['id']}/sql/find"
    body = {"sql": "SELECT * FROM search ORDER BY id", "term": "o'BRIEN", "columns": ["note", "id"], "after_row": -1, "after_column": -1}
    first = client.post(endpoint, json=body)
    assert first.status_code == 200, first.text
    assert first.json()["match"]["row"] == 2
    body.update(after_row=2, after_column=0)
    assert client.post(endpoint, json=body).json()["match"]["row"] == 1100
    body.update(after_row=1100)
    assert client.post(endpoint, json=body).json()["match"]["row"] == 2
    body.update(direction="previous", after_row=2)
    assert client.post(endpoint, json=body).json()["match"]["row"] == 1100
    body.update(term="%", after_row=-1, direction="next")
    assert client.post(endpoint, json=body).json()["match"]["row"] == 2
    body.update(term="not present")
    assert client.post(endpoint, json=body).json()["match"] is None
    body.update(term="1100", columns=["id"])
    assert client.post(endpoint, json=body).json()["match"]["row"] == 1100
    body.update(sql="SELECT * FROM search WHERE id > 1000 ORDER BY id DESC", term="o'brien", columns=["note"])
    assert client.post(endpoint, json=body).json()["match"]["row"] == 104
    assert client.post(endpoint, json={**body, "columns": ["missing"]}).status_code == 422
    assert client.post(endpoint, json={**body, "sql": "DELETE FROM search"}).status_code == 422
    assert client.post(endpoint, json={**body, "term": ""}).status_code == 422


def test_find_cell_reports_cell_ordinals_and_totals(client):
    node = upload(client, "find_counts.csv", b"a,b\nneedle,needle\nhay,needle\n")
    endpoint = f"/api/nodes/{node['id']}/sql/find"
    body = {"sql": "SELECT * FROM find_counts", "term": "needle", "columns": ["b", "a"]}
    for row, column_index, ordinal in [(0, 0, 1), (0, 1, 2), (1, 0, 3), (0, 0, 1)]:
        response = client.post(endpoint, json=body)
        assert response.status_code == 200, response.text
        payload = response.json()
        assert payload["total"] == 3
        assert (payload["match"]["row"], payload["match"]["column_index"], payload["match"]["ordinal"]) == (row, column_index, ordinal)
        body.update(after_row=row, after_column=column_index)
    body.update(direction="previous")
    assert client.post(endpoint, json=body).json()["match"]["ordinal"] == 3
    body.update(term="absent")
    assert client.post(endpoint, json=body).json() == {"match": None, "total": 0}


def test_visualize_bar_counts_top_values_and_other_bucket(client, tmp_path):
    db = tmp_path / "viz.duckdb"
    with duckdb.connect(str(db)) as con:
        con.execute("CREATE TABLE sales(region VARCHAR, price DOUBLE)")
        con.execute("INSERT INTO sales VALUES ('east', 10), ('east', 20), ('east', 30), ('west', 40), ('west', 50), (NULL, 60)")
        con.execute("INSERT INTO sales SELECT 'g' || i, 1 FROM range(31) t(i)")
    node = client.post("/api/nodes/attach", json={"path": str(db)}).json()
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'sales')['id']}"
    body = {"spec": {"chart": "bar", "encodings": {"category": "region"}, "metric": "count"}}
    response = client.post(base + "/visualize", json=body)
    assert response.status_code == 200, response.text
    payload = response.json()
    assert payload["chart"] == "bar"
    assert payload["elapsed_ms"] >= 0
    labels = [row["label"] for row in payload["rows"]]
    assert "east" in labels and "west" in labels
    east = next(row for row in payload["rows"] if row["label"] == "east")
    west = next(row for row in payload["rows"] if row["label"] == "west")
    assert east["value"] == 3
    assert west["value"] == 2
    assert len(payload["rows"]) == 30
    assert None not in labels
    # 33 non-null distinct regions (east, west, g0–g30); top 30 leave three g-groups in Other.
    assert payload["other_count"] == 3


def test_visualize_histogram_matches_filtered_profile_bins(client):
    node = upload(client, "hist.csv", b"group,amount\nscope,1\nscope,2\nscope,3\nother,100\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'hist')['id']}"
    request = {
        "filters": [{"column": "group", "operator": "=", "value": "scope"}],
        "spec": {"chart": "histogram", "encodings": {"value": "amount"}},
    }
    response = client.post(base + "/visualize", json=request)
    assert response.status_code == 200, response.text
    payload = response.json()
    assert payload["chart"] == "histogram"
    assert sum(bin_["count"] for bin_ in payload["bins"]) == 3
    stats = client.post(base + "/columns/amount/stats", json={"filters": request["filters"]})
    assert stats.status_code == 200, stats.text
    assert payload["bins"] == stats.json()["histogram"]


def test_visualize_sql_bar_and_rejects_unknown_columns_and_charts(client):
    node = upload(client, "items.csv", b"category,price\na,10\na,20\nb,30\n")
    sql = 'SELECT * FROM "main"."items"'
    endpoint = f"/api/nodes/{node['id']}/sql/visualize"
    ok = client.post(endpoint, json={"sql": sql, "spec": {"chart": "bar", "encodings": {"category": "category"}, "metric": "count"}})
    assert ok.status_code == 200, ok.text
    assert ok.json()["rows"] == [{"label": "a", "value": 2, "n": 2}, {"label": "b", "value": 1, "n": 1}]
    assert ok.json()["other_count"] == 0
    assert client.post(endpoint, json={"sql": sql, "spec": {"chart": "bar", "encodings": {"category": "missing"}}}).status_code == 422
    scatter = client.post(endpoint, json={"sql": sql, "spec": {"chart": "scatter", "encodings": {"x": "price", "y": "price"}}})
    assert scatter.status_code == 200, scatter.text
    assert scatter.json()["chart"] == "scatter"
    assert len(scatter.json()["points"]) == 3
    assert scatter.json()["total_points"] == 3
    assert client.post(f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'items')['id']}/visualize", json={
        "spec": {"chart": "histogram", "encodings": {"value": "category"}},
    }).status_code == 422


def test_visualize_scatter_carries_color_categories_and_rejects_unknown_color(client):
    node = upload(client, "scatter.csv", b"x,y,region\n1,10,east\n2,20,east\n3,30,west\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'scatter')['id']}"
    response = client.post(base + "/visualize", json={
        "spec": {"chart": "scatter", "encodings": {"x": "x", "y": "y", "color": "region"}},
    })
    assert response.status_code == 200, response.text
    points = response.json()["points"]
    assert sorted(point["color"] for point in points) == ["east", "east", "west"]
    assert client.post(base + "/visualize", json={
        "spec": {"chart": "scatter", "encodings": {"x": "x", "y": "y", "color": "missing"}},
    }).status_code == 422


def test_visualize_bar_aggregates_numeric_measure(client):
    node = upload(client, "agg.csv", b"region,amount\neast,10\neast,30\nwest,40\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'agg')['id']}"
    avg = client.post(base + "/visualize", json={"spec": {"chart": "bar", "encodings": {"category": "region", "value": "amount"}, "metric": "avg"}})
    assert avg.status_code == 200, avg.text
    rows = {row["label"]: row for row in avg.json()["rows"]}
    assert rows["east"]["value"] == 20
    assert rows["west"]["value"] == 40
    assert rows["east"]["n"] == 2
    median = client.post(base + "/visualize", json={"spec": {"chart": "bar", "encodings": {"category": "region", "value": "amount"}, "metric": "median"}})
    assert median.json()["rows"][0]["value"] in (20, 40, 10, 30)
    minimum = client.post(base + "/visualize", json={"spec": {"chart": "bar", "encodings": {"category": "region", "value": "amount"}, "metric": "min"}})
    mins = {row["label"]: row["value"] for row in minimum.json()["rows"]}
    assert mins == {"east": 10, "west": 40}


def test_visualize_metric_card_reduces_a_column_to_one_value(client):
    node = upload(client, "card.csv", b"region,amount\neast,10\neast,30\nwest,40\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'card')['id']}"

    def metric(spec):
        response = client.post(base + "/visualize", json={"spec": spec})
        assert response.status_code == 200, response.text
        return response.json()

    total = metric({"chart": "metric", "encodings": {"value": "amount"}, "metric": "sum"})
    assert total == {"chart": "metric", "value": 80, "rows": 3, "elapsed_ms": total["elapsed_ms"]}
    assert metric({"chart": "metric", "encodings": {"value": "amount"}, "metric": "avg"})["value"] == 80 / 3
    assert metric({"chart": "metric", "encodings": {"value": "region"}, "metric": "distinct"})["value"] == 2
    assert metric({"chart": "metric", "encodings": {}})["value"] == 3
    filtered = client.post(base + "/visualize", json={
        "spec": {"chart": "metric", "encodings": {"value": "amount"}, "metric": "sum"},
        "filters": [{"column": "region", "operator": "=", "value": "east"}],
    })
    assert filtered.json()["value"] == 40
    assert client.post(base + "/visualize", json={
        "spec": {"chart": "metric", "encodings": {"value": "region"}, "metric": "sum"}}).status_code == 422
    assert client.post(base + "/visualize", json={
        "spec": {"chart": "metric", "encodings": {"value": "missing"}, "metric": "count"}}).status_code == 422


def test_visualize_metric_formula_runs_read_only_aggregates(client):
    node = upload(client, "formula.csv", b"region,amount\neast,10\neast,30\nwest,40\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'formula')['id']}"

    def post(spec, **extra):
        return client.post(base + "/visualize", json={"spec": spec, **extra})

    card = post({"chart": "metric", "expression": 'sum("amount") / count(*)'})
    assert card.status_code == 200, card.text
    assert card.json()["value"] == 80 / 3
    east = post({"chart": "metric", "expression": "count(*) FILTER (WHERE \"region\" = 'east')"})
    assert east.json()["value"] == 2
    # The expression wins over the operation chips, and the filters still bind around it.
    filtered = post(
        {"chart": "metric", "expression": 'max("amount")', "encodings": {"value": "amount"}, "metric": "sum"},
        filters=[{"column": "region", "operator": "=", "value": "east"}],
    )
    assert filtered.json()["value"] == 30
    assert post({"chart": "metric", "expression": "sum(?)"}).status_code == 422
    assert post({"chart": "metric", "expression": "1); DROP TABLE formula; SELECT (1"}).status_code == 422
    assert post({"chart": "metric", "expression": 'sum("missing")'}).status_code == 422
    assert post({"chart": "metric", "expression": '"amount"'}).status_code == 422


def test_visualize_box_tukey_whiskers_outliers_and_groups(client):
    node = upload(client, "box.csv", b"region,amount\n" + b"".join(f"east,{i}\n".encode() for i in range(1, 11)) + b"east,100\n" + b"".join(f"west,{i}\n".encode() for i in range(2, 8)))
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'box')['id']}"
    single = client.post(base + "/visualize", json={"spec": {"chart": "box", "encodings": {"value": "amount"}}})
    assert single.status_code == 200, single.text
    payload = single.json()
    assert payload["chart"] == "box"
    group = payload["groups"][0]
    assert group["p25"] < group["median"] < group["p75"]
    assert group["whisker_low"] <= group["p25"]
    assert group["p75"] <= group["whisker_high"]
    assert 100 in group["outliers"] or 100.0 in group["outliers"]
    assert group["whisker_high"] < 100
    grouped = client.post(base + "/visualize", json={"spec": {"chart": "box", "encodings": {"value": "amount", "group": "region"}}})
    assert grouped.status_code == 200, grouped.text
    labels = {item["label"] for item in grouped.json()["groups"]}
    assert labels == {"east", "west"}
    east = next(item for item in grouped.json()["groups"] if item["label"] == "east")
    assert 100 in east["outliers"] or 100.0 in east["outliers"]
    assert client.post(base + "/visualize", json={"spec": {"chart": "box", "encodings": {"value": "region"}}}).status_code == 422


def test_visualize_bar_groups_into_aligned_series(client):
    node = upload(client, "grouped.csv", b"region,quarter,amount\neast,q1,10\neast,q2,20\nwest,q1,30\nwest,q2,40\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'grouped')['id']}"
    response = client.post(base + "/visualize", json={
        "spec": {"chart": "bar", "encodings": {"category": "region", "value": "amount", "group": "quarter"}, "metric": "sum"},
    })
    assert response.status_code == 200, response.text
    payload = response.json()
    assert payload["series"] == ["q1", "q2"]
    rows = {row["label"]: row["values"] for row in payload["rows"]}
    assert rows["east"] == [10, 20]
    assert rows["west"] == [30, 40]


def test_visualize_bar_folds_series_beyond_the_cap_into_other(client):
    body = b"region,tag,amount\n" + b"".join(f"east,t{i},{i}\n".encode() for i in range(10))
    node = upload(client, "manyseries.csv", body)
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'manyseries')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "bar", "encodings": {"category": "region", "value": "amount", "group": "tag"}, "metric": "sum"},
    }).json()
    assert len(payload["series"]) == 7
    assert payload["series"][-1] == "Other"
    assert len(payload["rows"][0]["values"]) == 7


def test_visualize_bar_layout_does_not_change_the_rows(client):
    node = upload(client, "layout.csv", b"region,quarter,amount\neast,q1,10\neast,q2,20\nwest,q1,30\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'layout')['id']}"
    encodings = {"category": "region", "value": "amount", "group": "quarter"}
    grouped = client.post(base + "/visualize", json={"spec": {"chart": "bar", "encodings": encodings, "metric": "sum", "layout": "grouped"}}).json()
    stacked = client.post(base + "/visualize", json={"spec": {"chart": "bar", "encodings": encodings, "metric": "sum", "layout": "stacked100"}}).json()
    assert grouped["rows"] == stacked["rows"]
    assert grouped["series"] == stacked["series"]


def test_visualize_bar_without_group_keeps_the_old_shape(client):
    node = upload(client, "plain.csv", b"region,amount\neast,10\nwest,30\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'plain')['id']}"
    payload = client.post(base + "/visualize", json={"spec": {"chart": "bar", "encodings": {"category": "region"}}}).json()
    assert payload["series"] is None
    assert all("values" not in row for row in payload["rows"])


def test_visualize_bar_rejects_an_unknown_group_column(client):
    node = upload(client, "badgroup.csv", b"region,amount\neast,10\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'badgroup')['id']}"
    assert client.post(base + "/visualize", json={
        "spec": {"chart": "bar", "encodings": {"category": "region", "group": "missing"}},
    }).status_code == 422


@pytest.mark.python_only
def test_visualize_scatter_returns_size_and_color_domains_over_the_whole_relation(client, monkeypatch):
    body = b"x,y,weight,region\n" + b"".join(f"{i},{i * 2},{i},r{i % 3}\n".encode() for i in range(1, 101))
    node = upload(client, "scales.csv", body)
    monkeypatch.setattr(backend_app, "SCATTER_LIMIT", 5)
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'scales')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "scatter", "encodings": {"x": "x", "y": "y", "size": "weight", "color": "weight"}},
    }).json()
    assert len(payload["points"]) == 5
    assert payload["size_domain"] == [1, 100]
    assert payload["color_kind"] == "numeric"
    assert payload["color_domain"] == [1, 100]


def test_visualize_scatter_labels_categorical_color_and_shape(client):
    node = upload(client, "shapes.csv", b"x,y,region,tier\n1,2,east,gold\n3,4,west,silver\n5,6,east,gold\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'shapes')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "scatter", "encodings": {"x": "x", "y": "y", "color": "region", "pattern": "tier"}},
    }).json()
    assert payload["color_kind"] == "categorical"
    assert sorted(payload["color_labels"]) == ["east", "west"]
    assert sorted(payload["shape_labels"]) == ["gold", "silver"]
    assert all("shape" in point for point in payload["points"])


def test_visualize_scatter_rejects_a_non_numeric_size(client):
    node = upload(client, "badsize.csv", b"x,y,region\n1,2,east\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'badsize')['id']}"
    assert client.post(base + "/visualize", json={
        "spec": {"chart": "scatter", "encodings": {"x": "x", "y": "y", "size": "region"}},
    }).status_code == 422


@pytest.mark.rust_only
def test_visualize_scatter_sample_is_repeatable(tmp_path):
    body = b"x,y,region\n" + b"".join(f"{i},{i * 2},r{i % 3}\n".encode() for i in range(20000))
    request = {"spec": {"chart": "scatter", "encodings": {"x": "x", "y": "y", "color": "region"}}}
    with make_client(tmp_path) as client:
        node = upload(client, "repeat.csv", body)
        base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'repeat')['id']}"
        first = client.post(base + "/visualize", json=request).json()
    # A new server run starts with empty caches, so the second sample is drawn afresh.
    with make_client(tmp_path) as restarted:
        second = restarted.post(base + "/visualize", json=request).json()
    assert len(first["points"]) == 5000
    assert first["points"] == second["points"]


def test_visualize_line_buckets_by_an_automatic_grain(client):
    body = b"day,amount\n" + b"".join(f"2026-01-{i:02d},{i}\n".encode() for i in range(1, 29))
    node = upload(client, "daily.csv", body)
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'daily')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "line", "encodings": {"x": "day", "y": "amount"}, "metric": "sum"},
    }).json()
    assert payload["chart"] == "line"
    # 27 days is 648 hours, over the 400-point budget, so the grain steps up to day.
    assert payload["grain"] == "day"
    assert len(payload["series"]) == 1
    assert len(payload["series"][0]["points"]) == 28


def test_visualize_line_honours_an_explicit_grain(client):
    body = b"day,amount\n" + b"".join(f"2026-01-{i:02d},{i}\n".encode() for i in range(1, 29))
    node = upload(client, "explicit.csv", body)
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'explicit')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "line", "encodings": {"x": "day", "y": "amount"}, "metric": "sum", "grain": "month"},
    }).json()
    assert payload["grain"] == "month"
    assert len(payload["series"][0]["points"]) == 1
    assert payload["series"][0]["points"][0]["y"] == sum(range(1, 29))


def test_visualize_line_splits_into_series_by_group(client):
    body = b"day,region,amount\n" + b"".join(
        f"2026-01-{i:02d},{'east' if i % 2 else 'west'},{i}\n".encode() for i in range(1, 11)
    )
    node = upload(client, "lineseries.csv", body)
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'lineseries')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "line", "encodings": {"x": "day", "y": "amount", "group": "region"}, "metric": "sum"},
    }).json()
    assert sorted(series["label"] for series in payload["series"]) == ["east", "west"]


def test_visualize_line_counts_rows_without_a_y_encoding(client):
    node = upload(client, "counted.csv", b"day\n2026-01-01\n2026-01-01\n2026-01-02\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'counted')['id']}"
    payload = client.post(base + "/visualize", json={"spec": {"chart": "line", "encodings": {"x": "day"}}}).json()
    assert [point["y"] for point in payload["series"][0]["points"]] == [2, 1]


def test_visualize_line_rejects_a_non_date_x(client):
    node = upload(client, "notdate.csv", b"x,y\n1,2\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'notdate')['id']}"
    assert client.post(base + "/visualize", json={
        "spec": {"chart": "line", "encodings": {"x": "x", "y": "y"}},
    }).status_code == 422


def test_visualize_pie_uses_the_tighter_slice_limit(client):
    body = b"tag,amount\n" + b"".join(f"t{i},{i}\n".encode() for i in range(20))
    node = upload(client, "slices.csv", body)
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'slices')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "pie", "encodings": {"category": "tag", "value": "amount"}, "metric": "sum"},
    }).json()
    assert payload["chart"] == "pie"
    assert len(payload["rows"]) == 8
    assert payload["other_count"] > 0


def test_visualize_pie_rejects_negative_values(client):
    node = upload(client, "negative.csv", b"tag,amount\na,5\nb,-3\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'negative')['id']}"
    response = client.post(base + "/visualize", json={
        "spec": {"chart": "pie", "encodings": {"category": "tag", "value": "amount"}, "metric": "sum"},
    })
    assert response.status_code == 422
    assert "negative" in response.json()["detail"].lower()


def test_visualize_pie_ignores_a_group_encoding(client):
    node = upload(client, "piegroup.csv", b"tag,quarter,amount\na,q1,5\na,q2,7\nb,q1,3\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'piegroup')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "pie", "encodings": {"category": "tag", "value": "amount", "group": "quarter"}, "metric": "sum"},
    }).json()
    assert payload["series"] is None
    assert all("values" not in row for row in payload["rows"])


def test_visualize_histogram_groups_share_bin_edges(client):
    body = b"region,amount\n" + b"".join(
        f"{'east' if i % 2 else 'west'},{i}\n".encode() for i in range(1, 101)
    )
    node = upload(client, "grouphist.csv", body)
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'grouphist')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "histogram", "encodings": {"value": "amount", "group": "region"}},
    }).json()
    assert sorted(series["label"] for series in payload["series"]) == ["east", "west"]
    edges = [(item["lower"], item["upper"]) for item in payload["bins"]]
    for series in payload["series"]:
        assert [(item["lower"], item["upper"]) for item in series["bins"]] == edges
    assert sum(item["count"] for item in payload["bins"]) == 100
    assert sum(item["count"] for series in payload["series"] for item in series["bins"]) == 100


def test_visualize_histogram_without_group_omits_series(client):
    node = upload(client, "plainhist.csv", b"amount\n1\n2\n3\n4\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'plainhist')['id']}"
    payload = client.post(base + "/visualize", json={"spec": {"chart": "histogram", "encodings": {"value": "amount"}}}).json()
    assert "series" not in payload


@pytest.mark.python_only
def test_visualize_histogram_skips_series_for_a_date_column(client):
    body = b"region,day\n" + b"".join(
        f"{'east' if i % 2 else 'west'},2026-01-{i:02d}\n".encode() for i in range(1, 29)
    )
    node = upload(client, "datehist.csv", body)
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'datehist')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "histogram", "encodings": {"value": "day", "group": "region"}},
    }).json()
    assert payload["bins"]
    assert "series" not in payload


@pytest.mark.rust_only
def test_visualize_histogram_groups_date_columns_into_series(client):
    body = b"region,day\n" + b"".join(
        f"{'east' if i % 2 else 'west'},2026-01-{i:02d}\n".encode() for i in range(1, 29)
    )
    node = upload(client, "datehistseries.csv", body)
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'datehistseries')['id']}"
    payload = client.post(base + "/visualize", json={
        "spec": {"chart": "histogram", "encodings": {"value": "day", "group": "region"}},
    }).json()
    edges = [(item["lower"], item["upper"]) for item in payload["bins"]]
    assert sorted(series["label"] for series in payload["series"]) == ["east", "west"]
    for series in payload["series"]:
        assert [(item["lower"], item["upper"]) for item in series["bins"]] == edges
    totals = [item["count"] for item in payload["bins"]]
    summed = [sum(series["bins"][index]["count"] for series in payload["series"]) for index in range(len(edges))]
    assert summed == totals
    assert sum(totals) == 28


def test_visualize_histogram_rejects_an_unknown_group(client):
    node = upload(client, "histbadgroup.csv", b"amount\n1\n2\n")
    base = f"/api/nodes/{node['id']}/datasets/{dataset(client, node, 'histbadgroup')['id']}"
    assert client.post(base + "/visualize", json={
        "spec": {"chart": "histogram", "encodings": {"value": "amount", "group": "missing"}},
    }).status_code == 422


def test_xlsx_later_sheet_row_limit_is_checked_before_writing(client, tmp_path):
    node = upload(client, "items.csv", b"value\n1\n")
    response = client.post("/api/exports", json={
        "format": "xlsx",
        "sheets": [
            export_sheet(node, "First", "SELECT repeat('x', 40000) AS v"),
            export_sheet(node, "Big", "SELECT 1 AS v FROM range(1048576)"),
        ],
    })

    assert response.status_code == 422
    assert response.json()["detail"] == (
        "XLSX holds at most 1,048,575 rows per sheet; filter the View or export it as CSV, Parquet or JSON"
    )
    assert not list(tmp_path.rglob(".export-*"))


@pytest.mark.python_only
def test_xlsx_stream_past_the_limit_is_422_and_leaves_no_file(client, tmp_path, monkeypatch):
    node = upload(client, "items.csv", b"value\n1\n")
    calls = []

    def fits(rows):
        # The count preflight passes; the stream then disagrees, as a volatile query can.
        calls.append(rows)
        return len(calls) == 1 or rows <= 3

    monkeypatch.setattr(backend_app, "sheet_fits", fits)

    response = client.post("/api/exports", json={
        "format": "xlsx", "sheets": [export_sheet(node, "Big", "SELECT * FROM range(10) t(i)")],
    })

    assert response.status_code == 422
    assert "1,048,575 rows per sheet" in response.json()["detail"]
    assert not list(tmp_path.rglob(".export-*"))
