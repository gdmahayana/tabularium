# SPDX-License-Identifier: AGPL-3.0-only
import openpyxl
from tabularium_sidecar.handlers import dispatch


def test_write_xlsx_angka_tetap_angka_dan_kosong_tetap_kosong(tmp_path):
    out = tmp_path / "tabel.xlsx"
    dispatch("write_xlsx", {
        "out_path": str(out),
        "sheets": [{
            "name": "Ringkasan/Uji",
            "title": "Tabel uji",
            "notes": ["Sumber: data sintetis"],
            "columns": ["Wilayah", "Nilai"],
            "rows": [["Kec A", 12.5], ["Kec B", None]],
        }],
    })
    wb = openpyxl.load_workbook(out)
    ws = wb["Ringkasan Uji"]
    assert ws["A1"].value == "Tabel uji"
    assert ws["A4"].value == "Wilayah"
    assert ws["B5"].value == 12.5
    assert ws["B6"].value is None
