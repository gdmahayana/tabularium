# Spesifikasi: dasbor Beranda dan publikasi untuk website

- **PRD:** KF-01 (status per periode dipakai sebagai gerbang), KF-13 (MS-Ind sebagai lampiran)
- **Status:** Diterapkan (migrasi 0010, 0011). Konsep disetujui pengguna 19 Des 2026.

## Beranda

- Satu dasbor, satu pilihan tahun untuk semua widget.
- Widget dipilih operator: `kartu` (satu angka + perubahan dari tahun lalu), `batang` (per kecamatan,
  garis rujukan kabupaten), `tren` (semua periode), `tabel` (1–8 indikator per kecamatan).
- Ukuran `kecil`, `sedang`, `lebar`. Urutan diatur dengan geser-lepas atau tombol panah, tersimpan
  di tabel `dashboard_widget` (hanya tata letak, bukan data).
- Widget bawaan disiapkan sekali (`app_config.dasbor_bawaan_disiapkan`) dari indikator Indeks Desa.
  Bila operator menghapusnya, tidak dibuat ulang.
- Setiap widget menampilkan: lencana status data gabungan (status terendah dari dataset sumber),
  tanda RPJMD bila `legal_basis` menyebut RPJMD, temuan pemeriksaan, sumber dan tanggal impor terakhir.
- Data Draf boleh tampil, dengan bingkai putus-putus.
- Ringkasan kesiapan: status setiap dataset untuk tahun terpilih.
- Indikator dihitung otomatis sesudah impor dan sesudah observasi disimpan; tombol "Hitung semua
  indikator" muncul bila ada hasil usang atau belum dihitung.

## Indikator

Hanya kelola definisi: dikelompokkan per dataset, cara hitung dalam bahasa biasa, MS-Ind bisa
diubah. Tidak ada tab Hasil; hasil terbaru tingkat kabupaten ditampilkan sebagai rujukan.

## Publikasi

- Hanya widget yang semua datanya berstatus Disetujui, Diserahkan, atau Diterima yang bisa
  dipilih. Gerbang yang sama diperiksa ulang di Rust (`cmd_tulis_publikasi`).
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
