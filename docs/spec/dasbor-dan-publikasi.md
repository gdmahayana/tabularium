# Spesifikasi: dasbor Beranda dan publikasi untuk website

- **PRD:** KF-01 (status per periode dipakai sebagai gerbang), KF-13 (MS-Ind sebagai lampiran)
- **Status:** Diterapkan (migrasi 0010, 0011). Konsep disetujui pengguna 19 Des 2026.

## Beranda

- Beranda dibuka per dataset (masukan pengguna 21 Des 2026): judul halaman adalah pilihan dataset,
  dan hanya widget yang memakai dataset itu yang tampil. Widget lintas dataset tampil di setiap
  dataset yang dipakainya. Pilihan terakhir disimpan di perangkat. Satu pilihan tahun untuk semua
  widget.
- Widget standar: susunan yang sama untuk setiap dataset, dibuat sekali klik ("Buat widget
  standar" bila dataset belum punya widget, atau "Kembalikan ke widget standar" di mode ubah):
  kartu untuk maks. 4 indikator, batang per kecamatan dan tren untuk indikator utama (bersatuan
  persen pertama), tabel ringkasan maks. 8 indikator.
- Status, sumber, tanggal impor, dan temuan dataset aktif tampil sekali di bawah judul.
- Ekspor hanya memuat widget dataset yang sedang dibuka.
- Widget dipilih operator: `kartu` (satu angka + perubahan dari tahun lalu), `batang` (per kecamatan,
  garis rujukan kabupaten), `tren` (semua periode), `tabel` (1–8 indikator per kecamatan).
- Ukuran `kecil`, `sedang`, `lebar`. Urutan diatur dengan geser-lepas atau tombol panah, tersimpan
  di tabel `dashboard_widget` (hanya tata letak, bukan data).
- Widget bawaan disiapkan sekali (`app_config.dasbor_bawaan_disiapkan`) dari indikator Indeks Desa.
  Bila operator menghapusnya, tidak dibuat ulang.
- Kartu widget hanya berisi judul, angka atau grafik, dan perubahan dari tahun lalu.
- Data Draf boleh tampil; statusnya terbaca di samping judul dataset.
- Indikator dihitung otomatis sesudah impor dan sesudah observasi disimpan; pemberitahuan dengan
  tombol "Hitung ulang" muncul bila ada hasil usang.
- Tombol di kepala halaman hanya pilihan tahun, "Ubah dasbor" (tambah, ubah, hapus, urutkan widget),
  dan "Ekspor".

## Indikator

Hanya kelola definisi: dikelompokkan per dataset, cara hitung dalam bahasa biasa, MS-Ind bisa
diubah. Tidak ada tab Hasil; hasil terbaru tingkat kabupaten ditampilkan sebagai rujukan.

## Publikasi

- Hanya widget yang semua datanya berstatus Disetujui, Diserahkan, atau Diterima yang bisa
  dipilih. Gerbang yang sama diperiksa ulang di Rust (`cmd_tulis_publikasi`).
- Susunan publikasi sama dengan Beranda: kisi 4 kolom, ukuran widget = lebar sel (kecil 1, sedang
  2, lebar 4). Kartu sejajar, grafik sedang berdampingan. Sumber cukup sekali di kaki halaman.
- Beranda memenuhi lebar jendela; grafik tetap ukuran aslinya dan berada di tengah sel.
- Pratinjau A4 berkop DPMD (kop dan logo diatur di halaman Publikasi, disimpan di perangkat).
- PDF dibuat lewat dialog cetak (Simpan sebagai PDF). Tidak butuh jaringan.
- "Simpan berkas website" menulis satu folder `publikasi-{tahun}-{judul}` berisi:
  - `NN-nama.png` untuk grafik,
  - `NN-nama.csv` (UTF-8 dengan BOM, pemisah titik koma, desimal titik, baris `#` untuk keterangan),
  - `NN-nama.html` (tabel siap tempel),
  - `publikasi.html` (seluruh halaman, cadangan bila cetak PDF tidak tersedia),
  - `tabel.xlsx` (satu lembar per widget, ditulis sidecar `write_xlsx`).
- Nama berkas dibersihkan ke `[A-Za-z0-9._-]`; folder tidak menimpa folder yang sudah ada.

## Belum

- Syarat "validasi terakhir tanpa galat" sebelum Diperiksa belum ditegakkan.
- Cuplikan versi (KF-04 penuh) belum ada.
