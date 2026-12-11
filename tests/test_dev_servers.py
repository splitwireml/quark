"""Dev server exposure checks (SPL-23 batch 5, SEC-9): Vite stays on loopback with no tunnel host."""

import re
from pathlib import Path

VITE_CONFIG = Path(__file__).resolve().parent.parent / "frontend" / "vite.config.ts"


def test_vite_config_binds_no_lan_host():
    assert "0.0.0.0" not in VITE_CONFIG.read_text()


def test_vite_config_allows_no_tunnel_host():
    assert "trycloudflare" not in VITE_CONFIG.read_text()


def test_vite_server_has_no_host_key():
    assert not re.search(r"\bhost\s*:", VITE_CONFIG.read_text())
