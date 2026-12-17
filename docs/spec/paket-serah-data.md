# Spesifikasi: paket serah data

- **PRD:** KF-05, KF-15, KF-16
- **Status:** Rancangan. Keputusan pengguna 17 Des 2026: serah data ke Walidata = input langsung ke portal;
  struktur isian portal belum ada dan disusun DPMD.

## Tujuan

Paket adalah arsip resmi satu dataset-periode pada versi tertentu, sekaligus bahan untuk mengisi portal.
Paket hanya bisa dibuat untuk status `disetujui` atau sesudahnya (gerbang KF-05).

## Isi paket

Satu folder: `<kode-dataset>_<periode>_v<versi>/`

| Berkas                    | Isi                                                                                                                                                                                               |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `data.csv`                | Satu baris per desa/kelurahan: kode wilayah Kemendagri, nama, kecamatan, periode, satu kolom per variabel; status nilai non-terisi memakai kode yang dijelaskan di metadata. UTF-8, pemisah koma. |
| `data.xlsx`               | Isi sama dengan `data.csv`, ditambah sheet keterangan kode status nilai.                                                                                                                          |
| `metadata.xlsx`           | MS-Keg, MS-Var, MS-Ind untuk dataset ini (lihat `metadata.md`).                                                                                                                                   |
| `laporan-pemeriksaan.pdf` | Ringkasan validasi, daftar peringatan dengan catatan tindak lanjut, data persetujuan Walidata Pendukung.                                                                                          |
| `lembar-input-portal.csv` | Nilai agregat sesuai profil isian portal DPMD, untuk diketik ke portal.                                                                                                                           |
| `manifest.json`           | Daftar berkas, hash SHA-256 tiap berkas, versi data, versi aturan validasi, waktu pembuatan.                                                                                                      |

Berita acara serah data tidak wajib. Bila dibutuhkan untuk arsip, templatnya bisa ditambahkan kemudian.

## Reprodusibilitas

Isi `data.csv`, `data.xlsx`, dan `metadata.xlsx` dibuat deterministik (urutan baris menurut kode wilayah,
urutan kolom menurut `sort_order`). Hash data sama untuk versi yang sama; waktu pembuatan hanya ada di `manifest.json`.

## Profil isian portal DPMD (KF-16)

Struktur isian portal untuk data DPMD belum ada. Profil disusun dari Daftar Data 2027 dan disimpan di
`profiles/` (aturan keras nomor 8), menggantikan `karangasem-sdi-v0.json` yang masih contoh. Hierarki tetap:
bidang, sub bidang, kategori, judul kolom, satuan. Setiap judul kolom harus lolos pemeriksaan kaidah nama
BPS. Profil ini menjadi usulan DPMD ke Walidata.

## Pencatatan serah data

Setelah data diinput ke portal, operator menandai status `diserahkan` dengan bukti (tangkapan layar atau
nomor laporan portal) dan tanggal input. Keputusan Walidata dicatat sebagai `diterima` atau dikembalikan ke `draf`.
