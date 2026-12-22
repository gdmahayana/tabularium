# ADR-0004: Baris dataset menunjuk ke daftar acuan, bukan selalu wilayah

- **Status:** Diterima (disetujui pengguna 22 Des 2026)
- **Tanggal:** 2026-12-22

## Konteks

`observation.unit_id` wajib menunjuk `ref_unit`, dan `ref_unit.level` hanya mengenal tingkat wilayah. Akibatnya
rekap pegawai per OPD atau satu angka anggaran tidak bisa dicatat, padahal Tabularium harus bisa dipakai untuk
segala jenis data dan oleh instansi lain.

## Opsi yang dipertimbangkan

1. `unit_id` boleh kosong. Kunci unik, indikator, dan pemeriksaan harus menangani dua keadaan, dan nama OPD
   tidak punya tempat.
2. Tabel terpisah per jenis data. Impor, audit, indikator, dan paket harus ditulis ulang untuk setiap jenis.
3. `ref_unit` menjadi baris milik sebuah daftar (`ref_list`); wilayah salah satunya, dan data tanpa acuan memakai
   satu baris tetap.

## Keputusan

Opsi 3. `observation` tidak berubah sehingga audit, kunci status, dan perbaikan data tetap berlaku. Trigger menjaga
baris nilai berasal dari daftar datasetnya.

## Konsekuensi

- `ref_unit` harus dibangun ulang karena CHECK pada `level`. SQLite menolak DROP TABLE selama kunci asing aktif, jadi
  migrasi 0014 berjalan dengan kunci asing mati di luar transaksi, lalu isi dan kunci asing diperiksa.
- Cadangan otomatis dibuat sebelum setiap pembaruan database.
- Area berisiko: migrasi, audit, dan indikator. Butuh tinjauan manusia.

## Bukti / hasil uji

- Database versi 0013 buatan `main` dengan 156 nilai sintetis dibuka oleh versi baru: jumlah dan total nilai sama,
  dan cadangan versi 0013 terbentuk. Belum diuji pada database pengguna.
- `dataset_umum_tests.rs`: impor OPD sampai dasbor dan paket, satu nilai keseluruhan, isi langsung, rasio lintas daftar.
