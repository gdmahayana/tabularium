# SPDX-License-Identifier: AGPL-3.0-only
"""Templat impor isian ditulis lalu dibaca lagi (docs/spec/impor-isian.md). Data sintetis."""
import json

import openpyxl
from tabularium_sidecar.handlers import dispatch


def test_templat_isian_dapat_diisi_lalu_dibaca(tmp_path):
    out = tmp_path / "templat.xlsx"
    dispatch("write_xlsx", {"out_path": str(out), "sheets": [
        {"name": "Indikator", "columns": ["Kode", "Nama", "Formula", "Alias", "Boleh Dipublikasikan"], "rows": []},
        {"name": "Widget", "columns": ["Bentuk", "Indikator"], "rows": []},
        {"name": "Petunjuk", "title": "Cara mengisi", "notes": ["Contoh"], "columns": ["Lembar", "Kolom"], "rows": [["Widget", "Bentuk"]]},
    ]})
    wb = openpyxl.load_workbook(out)
    # Nama yang diawali "Jumlah" bukan baris total di sini.
    wb["Indikator"].append(["a", "Jumlah A", "ratio(x, y)", "x", None])
    wb["Indikator"].append([None, None, None, "y", None])
    wb.save(out)

    def baca(sheet):
        return dispatch("read_table", {"path": str(out), "sheet": sheet, "out_dir": None, "keep_skipped": True})

    assert list(dispatch("inspect_file", {"path": str(out)})) == ["Indikator", "Widget", "Petunjuk"]
    isi = baca("Indikator")
    with open(isi["out_path"], encoding="utf-8") as f:
        baris = [json.loads(b) for b in f]
    assert isi["row_numbers"] == [2, 3]
    assert [b["alias"] for b in baris] == ["x", "y"]
    assert baris[0]["nama"] == "Jumlah A" and baris[1]["nama"] is None
    # Lembar templat yang tidak diisi tidak menggagalkan berkasnya.
    assert baca("Widget")["row_count"] == 0
