# ADR-0005: Baris bebas disimpan sebagai JSON, rekapnya sebagai observasi

- **Status:** Diusulkan (rancangan Tahap 3 disetujui pengguna 22 Des 2026; penyimpanannya menunggu tinjauan)
- **Tanggal:** 2026-12-22

## Konteks

Daftar aset punya satu baris per barang dengan kolom yang berbeda di setiap instansi. `observation` menyimpan satu
nilai per variabel, baris acuan, dan periode, sehingga barang tidak punya tempat. Indikator, dasbor, pemeriksaan,
kunci status, dan paket semuanya membaca `observation`.

## Opsi yang dipertimbangkan

1. Setiap barang menjadi baris daftar acuan. Daftar acuan dipakai bersama dan berlaku lintas periode, sehingga ribuan
   barang akan memenuhinya dan barang tanpa nomor register tidak punya nama.
2. Satu tabel SQL per dataset. Skema berubah saat pengguna menambah kolom, dan migrasi harus mengenal tabel itu.
3. Satu baris tabel per sel. Tipe terjaga, tetapi 20.000 barang dengan 10 kolom menjadi 200.000 baris dan audit.
4. Satu baris tabel per barang dengan isi JSON, dan kolomnya didefinisikan di `record_column`.

## Keputusan

Opsi 4. Isi divalidasi di Rust menurut `record_column` sebelum ditulis. Pengenal dan baris rincian disalin ke kolom
SQL, supaya keunikan dan kunci asing dijaga database. Rekap ditulis ke `observation` sebagai variabel biasa,
sehingga bagian lain aplikasi tidak perlu mengenal baris bebas.

## Konsekuensi

- Database tidak memeriksa tipe di dalam JSON. Penulisan harus lewat `record_service.rs`.
- Rekap adalah salinan. Setiap perubahan baris menghitungnya ulang dalam transaksi yang sama.
- Audit menyimpan isi baris dan tidak bisa dihapus. Kolom pribadi dikecualikan di ADR-0006.
- Area berisiko: migrasi, audit, dan indikator. Butuh tinjauan manusia.

## Bukti / hasil uji

- Dua database sintetis versi 0014 dan 0015 dibuka oleh versi ini: 173 dan 177 nilai tidak berubah, kunci asing
  utuh, dan cadangan terbentuk. Belum diuji pada database pengguna.
- `baris_bebas_tests.rs`: impor, impor ulang, pembatalan, rekap, pemeriksaan, kunci status, dan paket.
