# SPDX-License-Identifier: AGPL-3.0-only
import csv, datetime, io, pathlib, re, zipfile
import pandas as pd
from openpyxl import load_workbook
from openpyxl.utils.exceptions import InvalidFileException

SKIP = re.compile(r"(sub\s*total|total|jumlah|rekapitulasi|grand\s*total)\b", re.IGNORECASE)
NOTE = re.compile(r"(sumber|keterangan|catatan)\b", re.IGNORECASE)

def _is_skip(row):
    """Baris jumlah atau catatan kaki. Hanya teks pertama yang diperiksa dan harus di awal kata,
    supaya nama seperti Sumberejo atau Sumber Jaya dan isian teks biasa tidak ikut terbuang."""
    filled = [str(v).strip() for v in row if v is not None and str(v).strip()]
    first = next((v for v in filled if not v.replace(".", "").isdigit()), "")
    if SKIP.match(first):
        return True
    # "Sumber: ..." atau catatan yang berdiri sendiri di barisnya.
    return bool(NOTE.match(first)) and (len(filled) == 1 or ":" in first)

def _cell(v):
    """Tanggal menjadi teks TTTT-BB-HH; nilai lain apa adanya."""
    if isinstance(v, datetime.datetime):
        return v.date().isoformat()
    return v.isoformat() if isinstance(v, datetime.date) else v

def _frame(rows, first_no, names, labels, keep_skipped):
    """Baris data mulai `first_no` (nomor baris di berkas). Baris jumlah dan catatan kaki dicatat di
    attrs supaya pengguna tahu apa yang tidak ikut dibaca."""
    data, numbers, skipped = [], [], []
    for no, r in enumerate(rows, first_no):
        if all(v is None or not str(v).strip() for v in r):
            continue
        if _is_skip(r) and not keep_skipped:
            skipped.append(" ".join(str(v).strip() for v in r if v is not None)[:120])
            continue
        data.append([_cell(v) for v in r])
        numbers.append(no)
    df = pd.DataFrame(data, columns=names)
    df.attrs = {"skipped": skipped, "row_numbers": numbers, "labels": dict(zip(names, labels))}
    return df

def _label(v, name):
    return " ".join(str(v).split()) if v is not None and str(v).strip() else name

def read_template_sheet(ws, keep_skipped=False):
    """Baca sheet template TABULARIUM: baris 1=label, 2=satuan, 3=kode, 4+=data."""
    rows = list(ws.iter_rows(values_only=True))
    if len(rows) < 4:
        return pd.DataFrame()
    codes = [str(v).strip() if v else f"col_{i}" for i, v in enumerate(rows[2])]
    labels = [_label(v, c) for v, c in zip(rows[0], codes)]
    df = _frame(rows[3:], 4, codes, labels, keep_skipped)
    df = df.loc[:, ~df.columns.str.startswith("col_")]
    return df.reset_index(drop=True)

def read_messy_sheet(ws, min_text=3, keep_skipped=False):
    """Fallback: baca sheet tidak terstruktur (bukan template TABULARIUM)."""
    return _read_messy_rows(list(ws.iter_rows(values_only=True)), keep_skipped)

def _read_messy_rows(rows, keep_skipped=False):
    if not rows:
        return pd.DataFrame()
    best_i, best_score = 0, 0
    for i, row in enumerate(rows[:10]):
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
    labels = [_label(v, h) for v, h in zip(rows[best_i], hdr)]
    df = _frame(rows[best_i + 1:], best_i + 2, hdr, labels, keep_skipped)
    return df.dropna(axis=1, how="all").reset_index(drop=True)

def _is_tabularium_template(ws):
    """Deteksi template TABULARIUM: baris 3 kolom A berisi kode teknis italic."""
    rows = list(ws.iter_rows(values_only=True))
    if len(rows) < 3:
        return False
    row3 = rows[2]
    return row3[0] is not None and str(row3[0]).strip() in ("unit_wilayah", "period_value")

PLAIN = re.compile(r"-?(0|[1-9]\d*)(\.\d+)?")
INDONESIAN = re.compile(r"-?(\d{1,3}(\.\d{3})+|\d+)(,\d+)?")

def _csv_value(text, delimiter):
    """Angka CSV. Berkas berpemisah titik koma memakai koma desimal dan titik ribuan. Kode
    berawalan nol dan nomor lebih dari 15 angka (misalnya NIP) tetap teks, dan sel kosong bukan nol."""
    t = text.strip()
    if not t:
        return None
    if re.fullmatch(r"\d{16,}", t):
        return t
    if delimiter == ";" and INDONESIAN.fullmatch(t) and not re.match(r"-?0\d", t):
        t = t.replace(".", "").replace(",", ".")
    if PLAIN.fullmatch(t):
        return float(t) if "." in t else int(t)
    return text.strip()

def read_csv_file(path, keep_skipped=False):
    raw = pathlib.Path(path).read_bytes()
    try:
        text = raw.decode("utf-8-sig")
    except UnicodeDecodeError:
        text = raw.decode("cp1252")
    head = next((l for l in text.splitlines() if l.strip()), "")
    delimiter = max(";,\t", key=head.count)
    rows = [[_csv_value(v, delimiter) for v in r] for r in csv.reader(io.StringIO(text), delimiter=delimiter)]
    width = max((len(r) for r in rows), default=0)
    rows = [r + [None] * (width - len(r)) for r in rows]
    return {pathlib.Path(path).stem: _read_messy_rows(rows, keep_skipped)}

def read_excel_file(path, min_text=3, keep_skipped=False):
    try:
        if str(path).lower().endswith(".csv"):
            return read_csv_file(path, keep_skipped)
        wb = load_workbook(path, data_only=True)
    except FileNotFoundError:
        raise ValueError("Berkas tidak ditemukan. Mungkin sudah dipindahkan atau diganti nama. Pilih berkasnya lagi.") from None
    except PermissionError:
        raise ValueError("Berkas tidak bisa dibuka. Tutup dulu bila sedang dibuka di Excel, lalu pilih lagi.") from None
    except (zipfile.BadZipFile, InvalidFileException, KeyError):
        raise ValueError("Berkas ini bukan Excel yang bisa dibaca, atau rusak, atau terkunci kata sandi. "
                         "Buka di Excel, simpan ulang sebagai .xlsx tanpa kata sandi, lalu pilih lagi.") from None
    res = {}
    for name in wb.sheetnames:
        ws = wb[name]
        if _is_tabularium_template(ws):
            df = read_template_sheet(ws, keep_skipped)
            source = "template"
        else:
            df = read_messy_sheet(ws, min_text, keep_skipped)
            source = "messy"
        res[name] = df
        import sys; print(f"  Sheet [{name}] ({source}): {len(df)} baris x {len(df.columns)} kolom — {list(df.columns)}", file=sys.stderr)
    return res
