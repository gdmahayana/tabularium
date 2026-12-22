#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Buat ulang src-tauri/data/wilayah.csv dari db/wilayah.sql milik github.com/cahyadsn/wilayah.

Pakai: python3 scripts/buat_rujukan_wilayah.py wilayah.sql
Hasil: satu baris per wilayah, `kode,nama`, kode tanpa titik, urut kode. Tingkat diturunkan
dari panjang kode (2 provinsi, 4 kabupaten/kota, 6 kecamatan, 10 desa/kelurahan).
"""
import pathlib
import re
import sys

KELUAR = pathlib.Path(__file__).resolve().parent.parent / "src-tauri" / "data" / "wilayah.csv"


def baca(sql: str) -> dict[str, str]:
    baris = re.findall(r"\('([\d.]+)',\s*'((?:[^']|'')*)'\)", sql)
    return {kode.replace(".", ""): " ".join(nama.replace("''", "'").split()) for kode, nama in baris}


def main() -> None:
    data = baca(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8"))
    induk = {4: 2, 6: 4, 10: 6}
    for kode, nama in data.items():
        if len(kode) not in (2, 4, 6, 10) or not nama:
            sys.exit(f"Baris tidak dikenal: {kode} {nama!r}")
        if len(kode) > 2 and kode[: induk[len(kode)]] not in data:
            sys.exit(f"Induk {kode} tidak ada")
    isi = "".join(f"{k},{n}\n" for k, n in sorted(data.items()))
    KELUAR.write_text(isi, encoding="utf-8")
    print(f"{len(data)} wilayah ditulis ke {KELUAR}")


if __name__ == "__main__":
    main()
