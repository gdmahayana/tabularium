# SPDX-License-Identifier: AGPL-3.0-only
import json
import os
import subprocess
import sys


def test_pipa_selalu_utf8():
    """Windows memakai cp1252 untuk pipa; di sini ditiru lewat PYTHONIOENCODING."""
    nama = "Désa — Ubung ✓"
    req = {"id": 1, "method": "match_units", "params": {"names": [nama], "units": [{"id": 7, "name": nama}]}}
    p = subprocess.run(
        [sys.executable, "-m", "tabularium_sidecar.rpc"],
        input=(json.dumps(req, ensure_ascii=False) + "\n").encode("utf-8"),
        capture_output=True,
        env={**os.environ, "PYTHONIOENCODING": "cp1252"},
        timeout=60,
    )
    hasil = json.loads(p.stdout.decode("utf-8"))
    assert hasil["result"][0]["unit_name"] == nama
    assert hasil["result"][0]["match_kind"] == "persis"
