# ADR-0006: Isi kolom pribadi tidak masuk audit, dan penghapusan menyisakan baris tanpa identitas

- **Status:** Diusulkan (rancangan Tahap 4 disetujui pengguna 22 Des 2026; caranya menunggu tinjauan)
- **Tanggal:** 2026-12-22

## Konteks

Audit bersifat tambah-saja dan menyimpan isi baris sebelum dan sesudah. Untuk data per orang, itu berarti nama dan
NIP tidak pernah bisa dihapus. Rekap yang sudah disetujui juga tidak boleh berubah karena seseorang meminta datanya
dihapus.

## Opsi yang dipertimbangkan

1. Audit tetap menyimpan isinya, lalu disunting saat ada permintaan hapus. Audit menjadi sering diubah.
2. Isi pribadi dienkripsi per orang dan kuncinya dibuang saat dihapus. Butuh pengelolaan kunci yang belum ada.
3. Isi pribadi tidak pernah ditulis ke audit. Pembatalan impor memakai tabel sementara.

Untuk penghapusan: menghapus barisnya mengubah rekap bila dihitung ulang, sedangkan mengosongkan identitasnya tidak.

## Keputusan

Opsi 3, dan penghapusan mengosongkan kolom pribadi serta pengenal lalu mengisi `erased_at`.

## Konsekuensi

- Isi lama kolom pribadi tidak bisa dilihat dari riwayat.
- **Satu pengecualian pada audit:** menandai kolom yang sudah berisi menyamarkan isinya di audit lama. Trigger
  `audit_log_tolak_update` dilepas dan dipasang lagi dalam transaksi yang sama.
- **Satu pengecualian pada kunci periode:** `trg_record_kunci_upd` mengizinkan pengisian `erased_at` pertama kali,
  selama dataset, periode, dan rincian barisnya tetap. Trigger tidak memeriksa kolom lain; itu dijaga di Rust.
- `secure_delete` menyala untuk semua dataset, dan catatan WAL dikosongkan setelah penghapusan.
- Area berisiko: migrasi, audit, dan penghapusan data. Butuh tinjauan manusia.

## Bukti / hasil uji

- `data_pribadi_tests.rs` mencari nama dan NIP tiruan di semua tabel dan di berkas database serta WAL setelah
  penghapusan, dan memastikan rekap periode terkunci tetap sama.
- Dua database sintetis versi 0016 dibuka oleh versi ini: 197 dan 195 nilai tidak berubah dan cadangan terbentuk.
  Belum diuji pada database pengguna.
