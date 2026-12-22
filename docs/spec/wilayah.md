# Spesifikasi: wilayah sebagai dataset

- **Status:** Diminta pengguna 22 Desember 2026: wilayah diperlakukan sebagai dataset, bukan ditanam di
  kode, supaya aplikasi bisa dipakai daerah lain di Indonesia.
- **Kode:** `src-tauri/src/database/wilayah_service.rs`, `wilayah_lama.rs`, halaman `/wilayah`

## Prinsip

- Tidak ada nama atau kode daerah tertentu di kode, kecuali perbaikan data bawaan versi lama
  (`wilayah_lama.rs`).
- Satu database mengelola satu kabupaten atau kota. Pilihannya disimpan di `app_config.wilayah_utama`.
- Rujukan kode seluruh Indonesia (`src-tauri/data/wilayah.csv`, lihat README di folder itu) hanya sumber
  salinan. Setelah disalin ke `ref_unit`, isinya milik pengguna. Rujukan baru di versi aplikasi berikutnya
  tidak mengubah data diam-diam; pengguna membandingkan lalu memilih yang diterapkan.
- Id wilayah tetap saat nama atau kode berubah, jadi data yang sudah menempel ikut.
- Wilayah yang tidak berlaku lagi diberi `valid_to`, tidak dihapus. Semua perubahan masuk audit dengan alasan.

## Memilih daerah

Database baru menampilkan layar pilih daerah: provinsi, kabupaten/kota, nama instansi, singkatan. Daerah
yang tidak ada di rujukan bisa memakai berkas Excel atau CSV yang memuat baris kabupatennya. Sesudah itu
dataset Indeks Desa, indikator, metadata, dan dasbor bawaan disiapkan dengan nama daerah dan instansi itu.

Daerah bisa diganti selama belum ada satu pun nilai data. Wilayah lama dihapus bila tidak dipakai, dan nama
daerah di metadata bawaan ikut diganti. Sesudah ada data, penggantian ditolak.

Database dari versi sebelumnya tidak melihat layar ini: kabupaten yang sudah ada dicatat sebagai daerahnya.

## Memperbarui

Berkas dibaca dari kolom Kode dan Nama; tingkat dan induk diturunkan dari kode Kemendagri (2, 4, 6, atau 10
angka, boleh bertitik). Hasil "Unduh Excel" bisa disunting lalu dipakai lagi.

| Perbedaan | Arti                                                                   | Dicentang dari awal |
| --------- | ---------------------------------------------------------------------- | ------------------- |
| `kode`    | Nama sama (setingkat, tidak ganda) muncul di kode lain; id tetap       | ya                  |
| `nama`    | Kode sama, nama berbeda                                                | ya                  |
| `baru`    | Kode belum ada                                                         | ya                  |
| `aktif`   | Pernah dinonaktifkan, muncul lagi                                      | ya                  |
| `hilang`  | Tidak ada di daftar pembanding; bila dipilih, wilayahnya dinonaktifkan | tidak               |

Penerapan satu transaksi. Susunan wilayah berubah berarti hasil indikator ditandai usang.

## Impor data

Nama desa sering ganda dalam satu kabupaten (269 dari 514 kabupaten/kota). Karena itu:

- Pencocokan menerima nama, nama tanpa sebutan "Desa"/"Kelurahan" dan tanpa beda spasi, kode, atau
  "Sukamaju (Cikole)". Nama yang cocok dengan lebih dari satu desa, atau hanya mirip, ditolak dengan pesan.
- Template Excel sudah berisi nama semua desa/kelurahan; nama ganda ditulis bersama kecamatannya.

## Belum

- Sebutan setempat (gampong, nagari, distrik) di antarmuka.
- Profil portal selain Satu Data Karangasem (`docs/spec/paket-serah-data.md`, KF-16).
- Riwayat nama per periode: laporan periode lama memakai nama wilayah yang sekarang.
