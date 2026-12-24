# SPDX-License-Identifier: AGPL-3.0-only
import io, json, tempfile, pathlib, re, zipfile
import openpyxl
from openpyxl.styles import Font, PatternFill, Alignment

def _generate_template(params):
    dataset_name = params["dataset_name"]
    period_value = params.get("period_value", "")
    columns = params["columns"]
    out_path = params["out_path"]
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = dataset_name[:31]
    # Dataset tanpa acuan tidak punya kolom nama; kolom periodenya selalu ada.
    with_unit = params.get("with_unit", True)
    info = [("unit_wilayah", "Nama")] if with_unit else []
    if period_value or not with_unit:
        info.append(("period_value", "Periode"))
    info_cols = [code for code, _ in info]
    var_cols = [c["code"] for c in columns]
    all_cols = info_cols + var_cols
    label_cols = [name for _, name in info]
    label_cols += [c["name"] for c in columns]
    unit_cols = [""] * len(info)
    unit_cols += [c.get("unit", "") for c in columns]
    blue = PatternFill("solid", fgColor="4472C4")
    grey = PatternFill("solid", fgColor="D9D9D9")
    bold_white = Font(bold=True, color="FFFFFF")
    bold_black = Font(bold=True)
    for col, (lbl, unt) in enumerate(zip(label_cols, unit_cols), 1):
        h = ws.cell(row=1, column=col, value=lbl)
        h.fill = blue
        h.font = bold_white
        h.alignment = Alignment(horizontal="center", wrap_text=True)
        u = ws.cell(row=2, column=col, value=unt if unt else "")
        u.fill = grey
        u.font = bold_black
        u.alignment = Alignment(horizontal="center")
    for col, code in enumerate(all_cols, 1):
        c = ws.cell(row=3, column=col, value=code)
        c.font = Font(italic=True, color="808080")
    units = (params.get("units") or []) if with_unit else []
    for row, unit in enumerate(units, 4):
        ws.cell(row=row, column=1, value=unit)
    if period_value:
        for row in range(4, 4 + (len(units) or (16 if with_unit else 1))):
            ws.cell(row=row, column=len(info), value=period_value)
    ws.column_dimensions["A"].width = 25
    for i in range(2, len(all_cols) + 1):
        ws.column_dimensions[openpyxl.utils.get_column_letter(i)].width = 18
    ws.row_dimensions[1].height = 30
    wb.save(out_path)
    return {"out_path": out_path, "columns": all_cols}
from tabularium_sidecar.importer_excel import read_excel_file

def _inspect_file(params):
    path = params["path"]
    n_prev = int(params.get("preview_rows", 5))
    sheets = read_excel_file(path)
    result = {}
    for index, (name, df) in enumerate(sheets.items()):
        # Urutan di berkas dikirim terpisah: JSON yang lewat Rust diurutkan menurut nama.
        result[name] = {"index": index, "columns": list(df.columns), "row_count": len(df), "preview": json.loads(df.head(n_prev).to_json(orient="records", force_ascii=False)), "labels": df.attrs.get("labels", {}), "skipped": df.attrs.get("skipped", [])}
    return result

def _read_table(params):
    path = params["path"]
    sheet = params["sheet"]
    sheets = read_excel_file(path, keep_skipped=bool(params.get("keep_skipped")))
    if sheet not in sheets:
        raise ValueError(f"Sheet tidak ditemukan: {sheet}")
    df = sheets[sheet]
    out_dir = pathlib.Path(params.get("out_dir") or tempfile.gettempdir())
    out_dir.mkdir(parents=True, exist_ok=True)
    # Nama lembar Excel boleh memuat < > | " yang dilarang di nama berkas Windows.
    safe_sheet = re.sub(r'[<>:"/\\|?*\x00-\x1f]', "_", sheet)
    out_path = out_dir / ("import_" + pathlib.Path(path).stem + "_" + safe_sheet + ".jsonl")
    rows = json.loads(df.to_json(orient="records", force_ascii=False))
    fh = open(out_path, "w", encoding="utf-8")
    [fh.write(json.dumps(r, ensure_ascii=False) + chr(10)) for r in rows]
    fh.close()
    return {"out_path": str(out_path), "columns": list(df.columns), "row_count": len(df),
            "row_numbers": df.attrs.get("row_numbers", []), "skipped": df.attrs.get("skipped", [])}

def _match_units(params):
    names = params["names"]
    units = params["units"]
    results = []
    unit_index = {u["name"].strip().lower(): u for u in units}
    for raw in names:
        clean = str(raw).strip()
        norm = clean.lower()
        norm = re.sub(r"^desa\s+", "", norm)
        norm = re.sub(r"^kelurahan\s+", "", norm)
        norm = re.sub(r"[\t ]+", " ", norm).strip()
        matched = None
        kind = "tidak_cocok"
        if norm in unit_index:
            matched = unit_index[norm]
            kind = "persis" if clean == matched["name"] else "normalisasi"
        else:
            best, best_score = None, 0
            for uname, u in unit_index.items():
                score = _similarity(norm, uname)
                if score > best_score:
                    best_score, best = score, u
            if best and best_score >= 0.7:
                matched = best
                kind = "saran"
        results.append({
            "source_name": raw,
            "unit_id": matched["id"] if matched else None,
            "unit_name": matched["name"] if matched else None,
            "match_kind": kind,
        })
    return results

def _similarity(a, b):
    if not a or not b: return 0.0
    set_a, set_b = set(a.split()), set(b.split())
    if not set_a or not set_b: return 0.0
    inter = set_a & set_b
    return len(inter) / max(len(set_a), len(set_b))

def _write_xlsx(params):
    """Tulis tabel publikasi ke .xlsx. Setiap lembar: judul, catatan, header, baris.
    Angka disimpan sebagai angka; sel kosong (None) dibiarkan kosong, bukan nol."""
    out_path = params["out_path"]
    sheets = params.get("sheets") or []
    if not sheets:
        raise ValueError("Tidak ada tabel untuk ditulis.")
    wb = openpyxl.Workbook()
    wb.remove(wb.active)
    bold = Font(bold=True)
    head_fill = PatternFill("solid", fgColor="D9D9D9")
    used = set()
    for sh in sheets:
        name = re.sub(r"[\\/*?:\[\]]", " ", str(sh.get("name") or "Tabel"))[:31].strip() or "Tabel"
        base, k = name, 2
        while name in used:
            suffix = f" ({k})"
            name = base[: 31 - len(suffix)] + suffix
            k += 1
        used.add(name)
        ws = wb.create_sheet(name)
        r = 1
        if sh.get("title"):
            ws.cell(row=r, column=1, value=str(sh["title"])).font = Font(bold=True, size=12)
            r += 1
        for note in sh.get("notes") or []:
            ws.cell(row=r, column=1, value=str(note)).font = Font(italic=True, color="555555")
            r += 1
        if r > 1:
            r += 1
        columns = [str(c) for c in sh.get("columns") or []]
        for c, label in enumerate(columns, 1):
            cell = ws.cell(row=r, column=c, value=label)
            cell.font = bold
            cell.fill = head_fill
            cell.alignment = Alignment(wrap_text=True, vertical="bottom")
        for row in sh.get("rows") or []:
            r += 1
            for c, v in enumerate(row, 1):
                if v is None:
                    continue
                ws.cell(row=r, column=c, value=v if isinstance(v, (int, float)) else str(v))
        ws.column_dimensions["A"].width = 28
        for i in range(2, len(columns) + 1):
            ws.column_dimensions[openpyxl.utils.get_column_letter(i)].width = 18
    if params.get("deterministic"):
        _simpan_tetap(wb, out_path)
    else:
        wb.save(out_path)
    return {"out_path": out_path}

# Waktu paling awal yang bisa dicatat ZIP.
_WAKTU_TETAP = (1980, 1, 1, 0, 0, 0)

def _simpan_tetap(wb, out_path):
    """Simpan tanpa jejak waktu, supaya isi yang sama menghasilkan berkas yang sama persis."""
    buf = io.BytesIO()
    wb.save(buf)
    with zipfile.ZipFile(buf) as asal, zipfile.ZipFile(out_path, "w", zipfile.ZIP_DEFLATED) as tujuan:
        for nama in asal.namelist():
            isi = asal.read(nama)
            if nama == "docProps/core.xml":
                isi = re.sub(rb"(<dcterms:(created|modified)[^>]*>)[^<]*", rb"\g<1>1980-01-01T00:00:00Z", isi)
            info = zipfile.ZipInfo(nama, _WAKTU_TETAP)
            info.compress_type = zipfile.ZIP_DEFLATED
            tujuan.writestr(info, isi)

METHODS = {"write_xlsx": _write_xlsx, "inspect_file": _inspect_file, "read_table": _read_table, "generate_template": _generate_template, "match_units": _match_units}

def dispatch(method, params):
    if method not in METHODS:
        raise ValueError("Method tidak dikenal: " + method)
    return METHODS[method](params)
