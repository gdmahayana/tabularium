# SPDX-License-Identifier: AGPL-3.0-only
import sys, pathlib
import openpyxl
import pytest
sys.path.insert(0, str(pathlib.Path(__file__).parent.parent / "src"))
from tabularium_sidecar.importer_excel import read_excel_file

EXAMPLES = pathlib.Path(__file__).parent.parent.parent / "examples"

def test_pkk_messy_header():
    """File PKK berantakan: header baris 2, bukan baris judul."""
    result = read_excel_file(str(EXAMPLES / "pkk_2024_dummy.xlsx"))
    assert len(result) == 1
    sheet_name = list(result.keys())[0]
    df = result[sheet_name]
    assert "desa" in df.columns
    assert "jumlah_kelompok_pkk" in df.columns
    assert "jumlah_kelompok_binaan" in df.columns
    assert "jumlah_kader" in df.columns

def test_pkk_row_count():
    """Semua baris data terbaca, baris total/jumlah diabaikan."""
    result = read_excel_file(str(EXAMPLES / "pkk_2024_dummy.xlsx"))
    df = list(result.values())[0]
    # minimal 10 desa, maksimal 20 (data dummy 17 desa)
    assert 10 <= len(df) <= 20

def test_pkk_nilai_numerik():
    """Nilai jumlah kelompok harus numerik dan positif."""
    result = read_excel_file(str(EXAMPLES / "pkk_2024_dummy.xlsx"))
    df = list(result.values())[0]
    assert (df["jumlah_kelompok_pkk"].dropna() > 0).all()
    assert (df["jumlah_kader"].dropna() > 0).all()


def _template(tmp_path, **params):
    from tabularium_sidecar.handlers import dispatch
    out = tmp_path / "t.xlsx"
    dispatch("generate_template", {"dataset_name": "Uji", "out_path": str(out), "columns": [{"code": "pns", "name": "PNS"}], **params})
    return out

def test_templat_berisi_nama_baris_dan_catatan_kaki_dibuang(tmp_path):
    import openpyxl
    units = ["Sumberejo", "Sumber Jaya", "Sumber", "Totalindo"]
    out = _template(tmp_path, period_value="2025", units=units)
    wb = openpyxl.load_workbook(out)
    ws = wb.active
    for r in range(4, 8):
        ws.cell(row=r, column=3, value="jumlah tetap")
    ws.append(["Jumlah", None, 9])
    ws.append(["Sumber: laporan dinas", None, None])
    ws.append(["Catatan", None, None])
    wb.save(out)
    df = read_excel_file(str(out))["Uji"]
    assert list(df["unit_wilayah"]) == units
    assert set(df["period_value"]) == {"2025"}

def test_templat_tanpa_acuan(tmp_path):
    import openpyxl
    out = _template(tmp_path, with_unit=False, units=["Keseluruhan"])
    wb = openpyxl.load_workbook(out)
    wb.active.append([2024, 40])
    wb.active.append([2025, 0])
    wb.save(out)
    df = read_excel_file(str(out))["Uji"]
    assert list(df.columns) == ["period_value", "pns"]
    assert df.values.tolist() == [[2024, 40], [2025, 0]]

def test_judul_kolom_total_dan_keterangan_bukan_catatan_kaki(tmp_path):
    import openpyxl
    wb = openpyxl.Workbook()
    ws = wb.active
    for row in [["Rekapitulasi Pegawai"], [], ["No", "Nama OPD", "Total Pegawai", "Keterangan"], [1, "Dinas A", 5, "ada"], [2, "Dinas B", 7, None], ["Total", None, 12, None]]:
        ws.append(row)
    p = tmp_path / "opd.xlsx"
    wb.save(p)
    df = list(read_excel_file(str(p)).values())[0]
    assert list(df["nama_opd"]) == ["Dinas A", "Dinas B"]
    assert list(df["total_pegawai"]) == [5, 7]

def test_csv(tmp_path):
    p = tmp_path / "aset.csv"
    p.write_text("\ufeffKode;Nama OPD;Nilai;Luas\n0012;Dinas A;1.250.000;12,5\n0013;Dinas B;;0\n", encoding="utf-8")
    df = read_excel_file(str(p))["aset"]
    assert list(df["kode"]) == ["0012", "0013"]
    assert df["nilai"][0] == 1250000 and df["nilai"].isna()[1]
    assert list(df["luas"]) == [12.5, 0]
    p.write_text("nama,nilai\nA,1.5\n", encoding="utf-8")
    assert read_excel_file(str(p))["aset"]["nilai"][0] == 1.5

def test_csv_nomor_panjang_tetap_teks(tmp_path):
    p = tmp_path / "pegawai.csv"
    p.write_text("nip,nama\n900000000000000001,Rekaan A\n900000000000000002,Rekaan B\n", encoding="utf-8")
    assert list(read_excel_file(str(p))["pegawai"]["nip"]) == ["900000000000000001", "900000000000000002"]

def test_tanggal_dibaca_sebagai_tanggal(tmp_path):
    import datetime, openpyxl
    wb = openpyxl.Workbook()
    for row in [["Nama", "Diresmikan"], ["Pasar A", datetime.datetime(2024, 5, 17)], ["Pasar B", None]]:
        wb.active.append(row)
    p = tmp_path / "pasar.xlsx"
    wb.save(p)
    df = list(read_excel_file(str(p)).values())[0]
    assert df["diresmikan"][0] == "2024-05-17"


def test_baris_yang_dilewati_disebutkan_dan_bisa_diikutkan(tmp_path):
    """'Total Station' adalah nama barang. Operator harus tahu barisnya dilewati."""
    from tabularium_sidecar.handlers import dispatch
    f = tmp_path / "aset.csv"
    f.write_text("Daftar aset;;\nNama Barang;Nilai Perolehan (Rp);Kondisi\nMeja;10;Baik\n;;\nTotal Station;20;Baik\nLemari;5;Baik\nJumlah;35;\n", encoding="utf-8")
    info = dispatch("inspect_file", {"path": str(f)})["aset"]
    assert info["labels"] == {"nama_barang": "Nama Barang", "nilai_perolehan_rp": "Nilai Perolehan (Rp)", "kondisi": "Kondisi"}
    assert info["skipped"] == ["Total Station 20 Baik", "Jumlah 35"]
    hasil = dispatch("read_table", {"path": str(f), "sheet": "aset", "out_dir": str(tmp_path)})
    assert hasil["row_numbers"] == [3, 6]
    hasil = dispatch("read_table", {"path": str(f), "sheet": "aset", "out_dir": str(tmp_path), "keep_skipped": True})
    assert hasil["row_numbers"] == [3, 5, 6, 7] and hasil["skipped"] == []

def test_berkas_yang_tidak_terbaca_dijelaskan(tmp_path):
    rusak = tmp_path / "rusak.xlsx"
    rusak.write_bytes(b"bukan excel")
    with pytest.raises(ValueError, match="bukan Excel yang bisa dibaca"):
        read_excel_file(str(rusak))
    for nama in ("hilang.xlsx", "hilang.csv"):
        with pytest.raises(ValueError, match="tidak ditemukan"):
            read_excel_file(str(tmp_path / nama))

def test_urutan_lembar_mengikuti_berkas(tmp_path):
    from tabularium_sidecar.handlers import dispatch
    p = tmp_path / "dua.xlsx"
    wb = openpyxl.Workbook()
    wb.active.title = "PKK"
    wb.create_sheet("Isian")
    for ws in wb:
        ws.append(["desa", "jumlah"])
        ws.append(["Desa A", 1])
    wb.save(p)
    info = dispatch("inspect_file", {"path": str(p)})
    assert [n for n, _ in sorted(info.items(), key=lambda x: x[1]["index"])] == ["PKK", "Isian"]


def test_nama_lembar_terlarang_di_windows(tmp_path):
    from tabularium_sidecar.handlers import dispatch

    src = tmp_path / "data.xlsx"
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = 'Desa <1> "A" | B'
    ws.append(["Nama", "Jumlah"])
    ws.append(["Desa A", 1])
    wb.save(src)
    hasil = dispatch("read_table", {"path": str(src), "sheet": ws.title, "out_dir": str(tmp_path / "out")})
    nama = pathlib.Path(hasil["out_path"]).name
    assert not set('<>:"/\\|?*') & set(nama)
    assert hasil["row_count"] == 1
