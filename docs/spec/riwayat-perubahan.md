# Spesifikasi: riwayat perubahan

- **Sumber:** KF-18 (halaman Audit yang bisa disaring dan dicetak sebagai lampiran EPSS)
- **Status:** Diterapkan (`history_service.rs`, menu Riwayat perubahan, tab di Katalog). Tanpa migrasi.

## Yang ditampilkan

`audit_log` menyimpan satu catatan per nilai, jadi satu impor bisa berisi ratusan catatan. Layar menampilkan
**peristiwa**: catatan dalam satu batch digabung, dan catatan tanpa batch digabung per entitas per detik.
Perpindahan status selalu berdiri sendiri.
Impor isian formulir (`impor-isian.md`) menjadi satu peristiwa walaupun mengisi beberapa jenis entitas.

Tiap peristiwa menyebut waktu setempat, apa yang terjadi, datasetnya, periode, jumlah nilai, dan alasan. Rincian
(nilai lama dan baru, paling banyak 200 catatan) dan pelakunya terbuka saat diklik.

Saringan: dataset, jenis perubahan, dan rentang tanggal. Tab Riwayat Perubahan di Katalog memakai daftar yang sama
untuk satu dataset.

## Data pribadi

- Isi baris hanya ditampilkan bila datasetnya masih ada dan tidak punya kolom pribadi. Selain itu yang disebut hanya
  nomor baris dan nama kolom yang berubah, termasuk untuk kolom yang tidak ditandai pribadi seperti jabatan.
- Isi catatan pemeriksaan pada dataset seperti itu juga tidak ditampilkan, karena berupa teks bebas.
- Alasan tampil di layar apa adanya. Operator sudah diingatkan supaya tidak menulis nama di sana.

## PDF

"Simpan PDF" mencetak semua peristiwa yang cocok dengan saringan, bukan hanya yang sudah dimuat di layar. Nilai lama dan
baru tidak dicetak. Alasan pada dataset berisi data pribadi juga tidak dicetak.

## Id yang dipakai ulang

SQLite bisa memakai lagi id nilai dan dataset yang sudah dihapus. Catatan yang lebih lama dari penghapusannya tidak
dihubungkan ke nilai atau dataset yang sekarang ber-id sama.

## Batas

- Pembuatan dan metadata indikator, serta cadangan dan pemulihannya, belum menulis audit, jadi tidak ada di riwayat.
  Perubahan rumus, keterangan (`indikator-lintas-dataset.md`), dan pengarsipannya (`arsip.md`) tercatat.
- Desa dan variabel dari impor yang sudah dibatalkan tidak bisa disebut lagi.
- Pelaku masih "pengguna" untuk semua perubahan, karena aplikasi belum punya akun.
