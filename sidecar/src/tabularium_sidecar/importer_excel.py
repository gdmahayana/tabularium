# SPDX-License-Identifier: AGPL-3.0-only
import re, pandas as pd
from openpyxl import load_workbook

SKIP = re.compile(r"(sub\s*total|total|jumlah|rekapitulasi|grand\s*total)\b", re.IGNORECASE)
NOTE = re.compile(r"(sumber|keterangan|catatan)\b", re.IGNORECASE)

def _is_skip(row):
    """Baris jumlah atau catatan kaki. Hanya teks pertama yang diperiksa dan harus di awal kata,
    supaya desa seperti Sumberejo atau Sumber Jaya dan isian teks biasa tidak ikut terbuang."""
    filled = [str(v).strip() for v in row if v is not None and str(v).strip()]
    first = next((v for v in filled if not v.replace(".", "").isdigit()), "")
    if SKIP.match(first):
        return True
    # "Sumber: ..." atau catatan yang berdiri sendiri di barisnya.
    return bool(NOTE.match(first)) and (len(filled) == 1 or ":" in first)

def read_template_sheet(ws):
    """Baca sheet template TABULARIUM: baris 1=label, 2=satuan, 3=kode, 4+=data."""
    rows = list(ws.iter_rows(values_only=True))
    if len(rows) < 4:
        return pd.DataFrame()
    codes = [str(v).strip() if v else f"col_{i}" for i, v in enumerate(rows[2])]
    data = [
        list(r) for r in rows[3:]
        if any(v is not None for v in r) and not _is_skip(r)
    ]
    df = pd.DataFrame(data, columns=codes)
    df = df.loc[:, ~df.columns.str.startswith("col_")]
    return df.reset_index(drop=True)

def read_messy_sheet(ws, min_text=3):
    """Fallback: baca sheet tidak terstruktur (bukan template TABULARIUM)."""
    rows = list(ws.iter_rows(values_only=True))
    best_i, best_score = 0, 0
    SKIP_HEADER = re.compile(r"(subtotal|total|rekapitulasi|sumber|keterangan)", re.IGNORECASE)
    for i, row in enumerate(rows[:10]):
        # untuk kandidat header: skip hanya baris judul/total, bukan nama kolom biasa
        vals = " ".join(str(v) for v in row if v is not None)
        if SKIP_HEADER.search(vals):
            continue
        str_count = sum(1 for v in row if v is not None and isinstance(v, str) and v.strip())
        num_count = sum(1 for v in row if isinstance(v, (int, float)))
        # baris header biasanya lebih banyak teks daripada angka
        if str_count <= num_count:
            continue
        # minimal 2 kolom teks agar tidak salah ambil baris judul
        if str_count < 2:
            continue
        score = str_count
        if score > best_score:
            best_score, best_i = score, i
    hdr = []
    seen = {}
    for v in rows[best_i]:
        nm = re.sub(r"[	 ]+", "_", str(v or "col").strip().lower())
        nm = re.sub(r"[^a-z0-9_]", "", nm) or "col"
        if nm in seen:
            seen[nm] += 1
            nm = f"{nm}_{seen[nm]}"
        else:
            seen[nm] = 0
        hdr.append(nm)
    data = [
        list(r) for r in rows[best_i + 1:]
        if any(v is not None for v in r) and not _is_skip(r)
    ]
    return pd.DataFrame(data, columns=hdr).dropna(axis=1, how="all").reset_index(drop=True)

def _is_tabularium_template(ws):
    """Deteksi template TABULARIUM: baris 3 kolom A berisi kode teknis italic."""
    rows = list(ws.iter_rows(values_only=True))
    if len(rows) < 3:
        return False
    row3 = rows[2]
    return row3[0] is not None and str(row3[0]).strip() == "unit_wilayah"

def read_excel_file(path, min_text=3):
    wb = load_workbook(path, data_only=True)
    res = {}
    for name in wb.sheetnames:
        ws = wb[name]
        if _is_tabularium_template(ws):
            df = read_template_sheet(ws)
            source = "template"
        else:
            df = read_messy_sheet(ws, min_text)
            source = "messy"
        res[name] = df
        import sys; print(f"  Sheet [{name}] ({source}): {len(df)} baris x {len(df.columns)} kolom — {list(df.columns)}", file=sys.stderr)
    return res
