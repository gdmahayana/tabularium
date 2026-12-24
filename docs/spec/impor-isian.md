# Spesifikasi: impor isian formulir

- **Sumber:** permintaan pengguna 23 Desember 2026: semua isian yang perlu salin-tempel diusahakan bisa diimpor
- **Status:** Diterapkan (`form_import_service.rs`, `ImporIsian.svelte`). Tanpa migrasi dan tanpa metode sidecar baru.

Impor data (nilai per baris) tetap di menu Templat dan impor. Yang dibahas di sini adalah isian formulirnya.

## Berkas

Satu berkas Excel boleh memuat beberapa lembar. Urutan pemrosesan tetap, sehingga satu berkas bisa membuat dataset
beserta semua yang merujuknya:

Daftar Acuan, Kegiatan, Dataset, Kolom, Variabel, Rekap, Indikator, Aturan, Widget, Pemetaan Portal.

- Lembar dikenali dari namanya, kolom dari judulnya. Huruf besar, spasi, dan tanda baca diabaikan.
- CSV memuat satu jenis isian, dikenali dari nama berkas atau dari kolomnya.
- Lembar dan kolom asing tidak dibaca dan disebutkan di pratinjau. Lembar "Petunjuk" dilewati.
- Templat dibuat dari daftar kolom yang sama dengan pembacanya (`LEMBAR`), jadi tidak bisa berbeda.
- Kolom Dataset boleh kosong: yang dipakai adalah satu-satunya dataset di berkas, atau dataset yang sedang dibuka.
- Indikator memakai satu baris per bilangan. Baris lanjutan mengulang Kode, atau mengosongkan Kode dan Nama.

## Pratinjau dan simpan

Pratinjau menjalankan penyimpanan yang sebenarnya di dalam transaksi, lalu membatalkannya. Karena itu pemeriksaannya
sama dengan formulir. Setiap isian mendapat satu status:

| Status           | Arti                                                        |
| ---------------- | ----------------------------------------------------------- |
| Baru             | Akan dibuat                                                 |
| Dilengkapi       | Sudah ada; hanya bagian yang masih kosong yang diisi        |
| Sudah ada        | Tidak ada yang disimpan                                     |
| Perlu diperbaiki | Tidak bisa disimpan; lembar, baris, dan sebabnya disebutkan |

- Satu kesalahan menahan seluruh berkas. Isian lain tetap diperiksa supaya semua kesalahan terlihat sekaligus.
- Isi yang sudah ada tidak pernah ditimpa. Bagian yang berbeda disebutkan.
- Pengecualian: aturan bawaan yang belum pernah diubah disesuaikan dengan berkas. Aturan bawaan yang belum dibuat
  langsung dibuat sebagai aturan bawaan, sehingga pemeriksaan pertama tidak menambah aturan kedua.
- Mengimpor berkas yang sama dua kali tidak mengubah apa pun.

Satu impor tercatat sebagai satu peristiwa "Isian diimpor dari berkas" di Riwayat perubahan.

## Batas

- Belum bisa diimpor: status per periode, perbaikan data, catatan temuan, dan kop publikasi.
- Pembuatan indikator, widget, dan pemetaan belum menulis audit di aplikasi ini, jadi tidak dihitung dalam jumlah di riwayat.
- Mengubah isi yang sudah ada tetap lewat formulirnya.
