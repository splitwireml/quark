"""SPL-24 T6: the Rust CSV export writes the same bytes as Python's `csv.writer` in backend/app.py.

Each case exports one query through the Python app (in-process) and through the Rust dev server,
then compares the response bodies byte for byte. Cases where the two already differ are pinned
in RUST_TODAY to today's Rust bytes, so a rewrite of the encoder cannot change them unnoticed.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent))

import pytest
from fastapi.testclient import TestClient

from backend.app import create_app
from backend_client import make_client

pytestmark = pytest.mark.rust_only

CASES = {
    "null": "SELECT * FROM (VALUES (NULL::VARCHAR, 1), ('a', NULL), (NULL, NULL)) t(v, w)",
    "single_empty": "SELECT * FROM (VALUES (NULL::VARCHAR), (''), (chr(0)), ('x')) t(v)",
    "text": r"""SELECT * FROM (VALUES ('plain'), ('a,b'), ('say "hi"'), ('"'), ('cr' || chr(13) || 'x'),
        ('lf' || chr(10) || 'x'), ('crlf' || chr(13) || chr(10) || 'x'), (' padded '), ('héllo wörld'),
        ('日本語'), ('emoji 😀 𝄞 𐍈'), ('=1+1'), ('+1'), ('-1'), ('@SUM(1,1)'), (chr(9) || 'tab'),
        (chr(13) || 'lead'), ('bell' || chr(7) || 'x'), ('nul' || chr(0) || 'x'), ('x' || chr(65534)),
        (chr(0) || '=1+1'), (chr(7) || '-x'), (chr(65534) || '@x'),
        ('trailing,'), (',')) t(v)""",
    "double": """SELECT * FROM (VALUES (0.0::DOUBLE), ('-0.0'::DOUBLE), (-0.0), (1.0), (-1.5), (0.1), (1e16), (1e15),
        (9999999999999998.0), (1e-5), (1e-4), (0.0001234), (123456789.123), (5e-324),
        (1.7976931348623157e308), (2.5e-308), ('nan'::DOUBLE), ('inf'::DOUBLE), ('-inf'::DOUBLE),
        (1.0/3), (100.0), (12345678901234567890.0)) t(v)""",
    "real": "SELECT * FROM (VALUES (0.1::REAL), ('-0.0'::REAL), (1e16::REAL), ('nan'::REAL), ('inf'::REAL)) t(v)",
    "bool": "SELECT * FROM (VALUES (true), (false), (NULL)) t(v)",
    "small_ints": """SELECT 127::TINYINT a, (-128)::TINYINT b, 32767::SMALLINT c, (-2147483648)::INTEGER d,
        255::UTINYINT e, 65535::USMALLINT f, 4294967295::UINTEGER g""",
    "bigint": """SELECT * FROM (VALUES (0::BIGINT), (999999999999999), (1000000000000000),
        (-999999999999999), (-1000000000000000), (9223372036854775807), (-9223372036854775808)) t(v)""",
    "ubigint": "SELECT * FROM (VALUES (0::UBIGINT), (999999999999999), (18446744073709551615)) t(v)",
    "hugeint": """SELECT * FROM (VALUES (0::HUGEINT), (42), (170141183460469231731687303715884105727),
        (-170141183460469231731687303715884105728)) t(v)""",
    "uhugeint": "SELECT * FROM (VALUES (0::UHUGEINT), (340282366920938463463374607431768211455)) t(v)",
    "decimal": """SELECT * FROM (VALUES (0::DECIMAL(18,3)), (1.5), (-1.25), (123456789012.345),
        (999999999999999.999), (0.001)) t(v)""",
    "decimal_wide": """SELECT * FROM (VALUES (0::DECIMAL(38,10)), (1.5), (-0.0000000001),
        (1234567890123456789012345678.0123456789)) t(v)""",
    "decimal_small": "SELECT 1.5::DECIMAL(4,1) a, 12.34::DECIMAL(9,2) b, -0.5::DECIMAL(2,1) c",
    "date": "SELECT * FROM (VALUES (DATE '2024-02-29'), (DATE '1969-12-31'), (DATE '0001-01-01'), (DATE '9999-12-31')) t(v)",
    "timestamp": """SELECT * FROM (VALUES (TIMESTAMP '2024-01-02 03:04:05'), (TIMESTAMP '2024-01-02 03:04:05.123456'),
        (TIMESTAMP '1969-12-31 23:59:59.5'), (TIMESTAMP '2024-01-02 00:00:00')) t(v)""",
    "timestamp_units": """SELECT TIMESTAMP_S '2024-01-02 03:04:05' s, TIMESTAMP_MS '2024-01-02 03:04:05.123' ms,
        TIMESTAMP_NS '2024-01-02 03:04:05.123456789' ns""",
    "timestamptz": """SELECT * FROM (VALUES (TIMESTAMPTZ '2024-01-02 03:04:05+00'), (TIMESTAMPTZ '2024-07-01 12:00:00.25+05:30'),
        (TIMESTAMPTZ '1999-12-31 23:59:59-08')) t(v)""",
    "time": "SELECT * FROM (VALUES (TIME '00:00:00'), (TIME '12:34:56'), (TIME '23:59:59.000001')) t(v)",
    "timetz": "SELECT * FROM (VALUES (TIMETZ '12:34:56+02'), (TIMETZ '01:02:03.5-05:30')) t(v)",
    "interval": """SELECT * FROM (VALUES (INTERVAL '0 seconds'), (INTERVAL '1 day 2 hours'), (INTERVAL '-1 day'),
        (INTERVAL '3 days 00:00:00.000001'), (INTERVAL '-1 second'), (INTERVAL '1 month'), (INTERVAL '1 year 2 days')) t(v)""",
    "blob": r"""SELECT * FROM (VALUES ('\xAA\x00\xFF'::BLOB), (''::BLOB), ('abc'::BLOB)) t(v)""",
    "list": """SELECT * FROM (VALUES ([1, 2, NULL]), ([]::INTEGER[]), ([-1])) t(v)""",
    "list_text": """SELECT * FROM (VALUES (['a"b', 'c,d', 'é😀']), (['=x', NULL])) t(v)""",
    "list_double": """SELECT [0.1, '-0.0'::DOUBLE, 1e16, 1e-5, 'nan'::DOUBLE, 'inf'::DOUBLE] v""",
    "list_temporal": """SELECT [DATE '2024-01-02'] d, [TIMESTAMP '2024-01-02 03:04:05.5'] ts,
        [INTERVAL '1 day'] i, [1.5::DECIMAL(4,1)] decimals, [123456789012345678::BIGINT] big""",
    "struct": """SELECT {'a': 1, 'b': 'x"y', 'c': NULL} s, {'n': {'m': [1, 2]}, 'f': 0.5} nested""",
    "map": "SELECT MAP {'k': 1, 'j': 2} m, MAP {1: 'one'} numeric_keys",
    "uuid_enum_json": """SELECT '00000000-0000-0000-0000-000000000001'::UUID u, 'x'::ENUM('x', 'y') e,
        '{"a": [1, 2]}'::JSON j""",
    "header": 'SELECT 1 AS "a,b", 2 AS "say ""hi""", 3 AS "=formula", 4 AS "line\nbreak", 5 AS "\U0001F600"',
    "mixed_row": """SELECT 'a,b' t, '-0.0'::DOUBLE d, NULL::INTEGER n, DATE '2024-01-02' dt, 1e16::DOUBLE big,
        [1] l, {'k': 'v'} s FROM range(3)""",
}

# Kinds whose Rust bytes differ from Python's today: pinned so a rewrite keeps them as they are.
RUST_TODAY: dict[str, bytes] = {}


@pytest.fixture(scope="module")
def backends(tmp_path_factory):
    py_root, rs_root = tmp_path_factory.mktemp("python"), tmp_path_factory.mktemp("rust")
    with TestClient(create_app(py_root)) as python, make_client(rs_root) as rust:
        nodes = []
        for client in (python, rust):
            response = client.post("/api/nodes/upload", files={"file": ("seed.csv", b"value\n1\n")})
            assert response.status_code == 201, response.text
            nodes.append(response.json())
        yield (python, nodes[0]), (rust, nodes[1])


def export(client, node, sql):
    response = client.post("/api/exports", json={
        "format": "csv", "sheets": [{"node_id": node["id"], "name": "Parity", "sql": sql}],
    })
    assert response.status_code == 200, response.text
    return response.content


@pytest.mark.parametrize("case", CASES)
def test_csv_export_bytes_match_python(backends, case):
    (python, python_node), (rust, rust_node) = backends
    expected = export(python, python_node, CASES[case])
    actual = export(rust, rust_node, CASES[case])
    if case in RUST_TODAY:
        assert actual == RUST_TODAY[case]
        assert actual != expected, f"{case} now matches Python: drop it from RUST_TODAY"
    else:
        assert actual == expected
