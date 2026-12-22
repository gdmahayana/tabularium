# SPDX-License-Identifier: AGPL-3.0-only
import sys, pathlib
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

def test_desa_bernama_sumber_tidak_terbuang(tmp_path):
    import openpyxl
    from tabularium_sidecar.handlers import dispatch
    out = tmp_path / "t.xlsx"
    units = ["Sumberejo", "Sumber Jaya", "Sumber", "Totalindo"]
    dispatch("generate_template", {"dataset_name": "Uji", "period_value": "2025", "out_path": str(out),
                                   "units": units, "columns": [{"code": "ket", "name": "Ket"}]})
    wb = openpyxl.load_workbook(out)
    ws = wb.active
    for r in range(4, 8):
        ws.cell(row=r, column=3, value="jumlah tetap")
    ws.append(["Jumlah", None, 9])
    ws.append(["Sumber: laporan desa", None, None])
    ws.append(["Catatan", None, None])
    wb.save(out)
    df = read_excel_file(str(out))["Uji"]
    assert list(df["unit_wilayah"]) == units
    assert set(df["period_value"]) == {"2025"}

def test_daftar_wilayah_dibaca_lengkap(tmp_path):
    from tabularium_sidecar.handlers import dispatch
    out = tmp_path / "w.xlsx"
    rows = [["9901", "Kabupaten Uji", "kabupaten/kota", ""], ["9901012001", "Sumberejo", "desa", "Utara"]]
    dispatch("write_xlsx", {"out_path": str(out), "sheets": [
        {"name": "Wilayah", "columns": ["Kode", "Nama", "Tingkat", "Kecamatan"], "rows": rows}]})
    df = read_excel_file(str(out))["Wilayah"]
    assert list(df["kode"]) == ["9901", "9901012001"]
    assert list(df["nama"]) == ["Kabupaten Uji", "Sumberejo"]
