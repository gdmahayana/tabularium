# Spesifikasi: validasi silang dan halaman Kualitas Data

- **PRD:** KF-07 sampai KF-10
- **Status:** Diterapkan (migrasi 0012, `quality_service.rs`, menu Kualitas Data)

## Tujuan

Data baru bisa berstatus Diperiksa setelah lolos pemeriksaan otomatis. Temuan data 2025 (satu kecamatan
tercatat 7 dari 8 desa; dua sumber mencatat jumlah Desa Mandiri yang berbeda) harus tertangkap di sini.

## Jenis aturan

Aturan disimpan di `validation_rule`, berversi, dan bertingkat `fail` (galat) atau `warning` (peringatan).

| kind             | Parameter (`params_json`)                                                                                   | Asal     | Yang diperiksa                                           |
| ---------------- | ----------------------------------------------------------------------------------------------------------- | -------- | -------------------------------------------------------- |
| `coverage`       | `{"units":"desa_kelurahan"}` (atau `desa`, `kecamatan`, `kabupaten`)                                        | standar  | Setiap wilayah dalam cakupan punya data                  |
| `completeness`   | `{}`                                                                                                        | standar  | Variabel terisi; galat bila wajib, selain itu peringatan |
| `validity`       | `{"min":0,"max":100}`                                                                                       | standar  | Angka dalam batas; persen 0–100 = galat                  |
| `period_change`  | `{"max_change_pct":50}`                                                                                     | standar  | Perubahan ekstrem dari periode sebelumnya                |
| `village_status` | `{}`                                                                                                        | standar  | Khusus Indeks Desa: status sesuai skor                   |
| `cross_check`    | `{"left":{"type":"variable","id":1},"right":{"type":"indicator","id":2},"level":"kabupaten","tolerance":0}` | pengguna | Dua data sama, lintas dataset atau dengan indikator      |
| `sum_equals`     | `{"total":1,"parts":[2,3],"tolerance":0}`                                                                   | pengguna | Total = jumlah rincian                                   |
| `ratio_bound`    | `{"num":2,"den":1}`                                                                                         | pengguna | Bagian ≤ keseluruhan                                     |

- Aturan standar dibuat otomatis dan seragam untuk semua dataset. Cakupan mengikuti tingkat wilayah
  terendah yang dipakai dataset; kelurahan ikut dihitung, kecuali Indeks Desa.
- Aturan standar bisa diubah atau dimatikan, tidak bisa dihapus. Mengubah, mematikan, dan menghapus wajib
  beralasan dan tercatat di audit, karena melonggarkan pemeriksaan.
- Aturan yang memakai variabel terarsip dilewati.

## Perilaku

- Temuan dihitung dari data terkini setiap halaman dibuka, jadi tidak ada hasil yang kedaluwarsa.
- **Gerbang draf → diperiksa** (`gerbang`): tidak ada galat, dan setiap peringatan punya catatan. Validasi
  dijalankan ulang dalam transaksi perpindahan status. Bila lolos, hasil, versi aturan, dan catatan
  diarsipkan ke `validation_run` dan `validation_issue` sebagai bukti pemeriksaan.
- Catatan terikat pada aturan, wilayah, dan nilainya. Bila nilainya berubah, catatan tidak berlaku lagi.
- Kosong bukan nol: rincian yang belum terisi tidak dijumlahkan sebagai nol, dan perbandingan yang salah
  satu sisinya belum punya data menjadi satu peringatan. Perubahan dari nol dilewati.
- Nilai wilayah pada `cross_check` = nilai yang tercatat langsung di wilayah itu, atau jumlah wilayah di
  bawahnya. Indikator dihitung langsung tanpa menulis hasil.
- Pemeriksaan saat impor (`validation_service.rs`) tetap berjalan atas baris berkas sebelum disimpan.

## Halaman Kualitas Data

Satu pilihan dataset dan periode, lalu empat tab: Temuan, Perbaiki data, Riwayat perbaikan, Aturan.
Tombol "Perbaiki" pada temuan membuka tabel isian yang sudah disaring ke wilayah itu.

## Belum

- Nomor baris Excel pada temuan data tersimpan (baris asal tidak disimpan di observasi).
- Laporan pemeriksaan cetak (bagian dari paket serah data, KF-15).
