# Spesifikasi: paket serah data

- **PRD:** KF-05, KF-15, KF-16
- **Status:** KF-15 diterapkan (migrasi 0013); KF-16 belum. Keputusan pengguna 17 Des 2026: serah data ke Walidata = input langsung ke portal;
  struktur isian portal belum ada dan disusun DPMD.

## Tujuan

Paket adalah arsip resmi satu dataset-periode pada versi tertentu, sekaligus bahan untuk mengisi portal.
Paket hanya bisa dibuat untuk status `disetujui` atau sesudahnya (gerbang KF-05) dan bila metadatanya lengkap.

Paket berlaku untuk persetujuan terakhir. Bila data kembali ke draf lalu disetujui lagi, paket lama tidak
dihitung dan harus dibuat ulang sebelum data bisa ditandai `diserahkan`.

## Isi paket

Satu folder: `<nama-dataset>_<periode>_v<versi>/`. Bila sudah ada, nama baru diberi akhiran `-2`, `-3`, dan
seterusnya; paket lama tidak pernah ditimpa. Berkas ditulis di folder sementara dulu, jadi paket tidak pernah setengah jadi.

| Berkas                    | Isi                                                                                                                                                                                                            |
| ------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `data.csv`                | Satu baris per desa/kelurahan: kode wilayah Kemendagri, nama, kecamatan, periode, satu kolom per variabel; status nilai non-terisi memakai kode yang dijelaskan di metadata. UTF-8, pemisah koma.              |
| `data.xlsx`               | Isi sama dengan `data.csv`, ditambah sheet keterangan kode status nilai.                                                                                                                                       |
| `metadata.xlsx`           | Dataset, MS-Keg, MS-Var, MS-Ind, dan riwayat perubahan (lihat `metadata.md`).                                                                                                                                  |
| `metadata.json`           | Isi sama dengan `metadata.xlsx`, untuk dibaca mesin.                                                                                                                                                           |
| `laporan-pemeriksaan.pdf` | Lima pokok UU 28/2026 Pasal 102 ayat (4): kualitas data, kesesuaian metodologi, keakuratan dan kemutakhiran, kepatuhan Standar Data, penerapan Standar Keamanan Data; ditambah persetujuan Walidata Pendukung. |
| `lembar-input-portal.csv` | Nilai indikator untuk kabupaten dan tiap kecamatan, siap diketik ke portal. Memakai judul dan satuan dari pemetaan Lembar Input SDI bila ada. Tidak dibuat untuk data terbatas atau tertutup.                  |
| `manifest.json`           | Daftar berkas, hash SHA-256 tiap berkas, versi data, versi aturan validasi, waktu pembuatan.                                                                                                                   |

Berita acara serah data tidak wajib. Bila dibutuhkan untuk arsip, templatnya bisa ditambahkan kemudian.

Baris `data.csv` mencakup semua wilayah cakupan dataset. Wilayah tanpa catatan nilai ditulis `belum_ada`, bukan nol.

Indikator yang juga memakai dataset lain yang belum disetujui tidak masuk `lembar-input-portal.csv`; namanya
disebut di laporan pemeriksaan.

## Reprodusibilitas

Semua berkas selain `manifest.json` dibuat deterministik (urutan baris menurut kode wilayah,
urutan kolom menurut `sort_order`). Hash data sama untuk versi yang sama; waktu pembuatan hanya ada di `manifest.json`.

## Profil isian portal DPMD (KF-16)

Belum diterapkan, karena Daftar Data 2027 belum final. Sampai profil ada, lembar input portal memakai domain
dataset sebagai bidang dan nama dataset sebagai kategori.

Struktur isian portal untuk data DPMD belum ada. Profil disusun dari Daftar Data 2027 dan disimpan di
`profiles/` (aturan keras nomor 8), menggantikan `karangasem-sdi-v0.json` yang masih contoh. Hierarki tetap:
bidang, sub bidang, kategori, judul kolom, satuan. Setiap judul kolom harus lolos pemeriksaan kaidah nama
BPS. Profil ini menjadi usulan DPMD ke Walidata.

## Pencatatan serah data

Setelah data diinput ke portal, operator menandai status `diserahkan` dengan bukti (tangkapan layar atau
nomor laporan portal) dan tanggal input. Keputusan Walidata dicatat sebagai `diterima` atau dikembalikan ke `draf`.

## Belum diterapkan

- Profil isian portal DPMD (KF-16).
- Tanda "DRAF" pada Lembar Input SDI untuk data yang belum disetujui (sisa KF-05).
