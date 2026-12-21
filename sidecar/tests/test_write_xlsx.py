# SPDX-License-Identifier: AGPL-3.0-only
import time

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


def test_write_xlsx_deterministic_menghasilkan_berkas_sama(tmp_path):
    lembar = [{"name": "Data", "columns": ["Wilayah", "Nilai"], "rows": [["Desa A", 0], ["Desa B", None]]}]
    hasil = []
    for i in range(2):
        out = tmp_path / f"{i}.xlsx"
        dispatch("write_xlsx", {"out_path": str(out), "sheets": lembar, "deterministic": True})
        hasil.append(out.read_bytes())
        time.sleep(1.1)  # waktu simpan openpyxl berketelitian satu detik
    assert hasil[0] == hasil[1]
    ws = openpyxl.load_workbook(tmp_path / "0.xlsx")["Data"]
    assert ws["B2"].value == 0
    assert ws["B3"].value is None
