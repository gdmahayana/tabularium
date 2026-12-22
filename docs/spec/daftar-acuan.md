# Spesifikasi: mengelola daftar acuan

- **Sumber:** rancangan data umum yang disetujui pengguna 22 Des 2026, Tahap 2
- **Kode:** `ref_list_edit_service.rs`, `region_reference.rs`, migrasi 0015, halaman `/katalog/acuan/[id]`
- **Dasar:** `docs/spec/dataset-umum.md`, `docs/adr/0004-daftar-acuan.md`

## Tempatnya di aplikasi

Daftar acuan tampil di Katalog bersama dataset, dengan penanda "Acuan", jumlah baris, dan banyaknya dataset yang
memakainya. Penyimpanannya tetap terpisah, karena daftar tidak punya periode dan dipakai bersama.

## Prinsip

- Id baris tetap saat nama atau kodenya berubah, jadi data yang sudah menempel ikut.
- Baris yang tidak berlaku lagi diberi `valid_to`, tidak dihapus. Data lamanya tetap terhitung.
- Semua perubahan masuk audit dengan alasan, lalu rekap indikator dihitung ulang.
- Daftar hanya bisa dihapus selama belum dipakai dataset atau daftar lain.

## Daftar wilayah

Tidak ada daerah yang diwajibkan. Database baru mulai kosong; pengguna mengambil kabupaten atau kota dari rujukan
nasional (`src-tauri/data/wilayah.csv`, 514 daerah) bila membutuhkannya, dan boleh lebih dari satu. Seluruh
kabupaten dan kota di satu provinsi juga bisa diambil sebagai daftar biasa. Rujukan baru di versi aplikasi berikutnya
tidak mengubah daftar diam-diam; pengguna membandingkan lalu memilih yang diterapkan.

Dataset Indeks Desa dipasang atas permintaan dari Katalog Data. Database lama yang sudah memilikinya tidak berubah.
Perbaikan data bawaan lama berkode 5108 hanya berjalan bila 5108 tercatat bernama Karangasem, karena kode itu
sebenarnya Buleleng.

## Memperbarui dari berkas

Kolom Nama wajib (boleh berjudul nama daftarnya, misalnya OPD). Kolom Kode dan Terhubung ke boleh ada. Hasil "Unduh
Excel" bisa disunting lalu dipakai lagi.

| Perbedaan | Arti                                                          | Dicentang dari awal |
| --------- | ------------------------------------------------------------- | ------------------- |
| `ubah`    | Nama, kode, atau hubungan berbeda; id tetap                   | ya                  |
| `baru`    | Belum ada di daftar                                           | ya                  |
| `aktif`   | Pernah dinonaktifkan, muncul lagi                             | ya                  |
| `hilang`  | Tidak ada di pembanding; bila dipilih, barisnya dinonaktifkan | tidak               |

Baris dipasangkan menurut kode, lalu menurut nama yang tidak ganda. Baris yang namanya berubah sekaligus baru diberi
kode tidak bisa dikenali dan muncul sebagai `baru` dan `hilang`; ubah salah satunya dulu. Sel kosong berarti tidak
disebut, jadi kode dan hubungan lama tidak dihapus. Penerapan satu transaksi.

## Menghubungkan daftar

Daftar buatan bisa direkap per baris daftar lain, misalnya sekolah per kecamatan. Setelah dihubungkan:

- indikator dihitung juga untuk setiap baris tujuan, dan dasbor merinci menurut tujuannya;
- indikator gabungan (murid per penduduk) bisa dihitung per kecamatan, tidak hanya di total;
- baris yang belum dihubungkan tetap masuk total, dan jumlahnya ditampilkan sebagai temuan di dasbor.

Hubungan tidak berantai: daftar tujuan tidak boleh punya hubungan sendiri. Mengganti tujuan mengosongkan hubungan
yang sudah diisi.

## Batas

- Nama daerah dan instansi bawaan di kop publikasi, formulir metadata, dan profil Lembar Input SDI masih DPMD Karangasem.
- Riwayat nama per periode belum ada; laporan periode lama memakai nama yang sekarang.
