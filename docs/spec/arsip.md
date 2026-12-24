# Spesifikasi: arsip dataset dan indikator, ganti nama, urutan variabel

- **Status:** Diterapkan (migrasi 0019, `archive_service.rs`, Katalog Data, halaman Indikator)

Mengarsipkan tidak menghapus apa pun. Yang diarsipkan berhenti tampil dan dihitung, dan bisa dipulihkan.

## Dataset

- Tombol Arsipkan di halaman dataset. Dataset terarsip ada di daftar terlipat di bawah Katalog Data, dengan tombol
  Pulihkan. Bila halamannya dibuka lewat tautan lama, hanya riwayat dan tombol Pulihkan yang tampil.
- Dataset terarsip tidak tampil di Beranda, impor, isi langsung, Kualitas Data, status periode, paket serah data, dan
  pilihan variabel. Variabelnya juga tidak dijumlahkan di Lembar SDI.
- Indikator yang hanya memakai dataset itu ikut diarsipkan. Waktu arsipnya sama dengan waktu arsip dataset, sehingga
  pemulihan dataset memulihkan indikator itu saja, bukan yang sudah diarsipkan lebih dulu.
- **Ditolak** bila dataset dipakai indikator lintas dataset yang masih aktif, karena angka dataset lain ikut berubah.
- Namanya tetap terpakai: dataset baru tidak bisa memakai nama dataset yang diarsipkan.

## Indikator

- Tombol Arsipkan indikator di halaman Indikator; daftar yang diarsipkan ada di bawah daftar indikator.
- Widget Beranda tidak menampilkan indikator terarsip, tetapi susunannya tetap tersimpan dan muncul lagi sesudah
  dipulihkan. Widget yang diubah operator selama indikatornya diarsipkan tidak memuatnya lagi.
- Pemulihan ditolak selama dataset atau variabelnya masih diarsipkan. Sesudah dipulihkan, periode yang datanya masuk
  selama diarsipkan langsung dihitung.

Sebelum mengarsipkan, dialog menyebut indikator yang ikut dan kolom Lembar SDI yang kehilangan sumbernya.

## Ganti nama dataset

"Ubah nama" mengubah nama, deskripsi, domain, dan penanggung jawab. Sumber data diubah di tab Metadata. Dataset bawaan
Indeks Desa dikenali dari id-nya, jadi boleh diganti namanya.

## Urutan variabel

"Atur urutan" di tab Variabel memindah variabel dengan tombol naik dan turun, lalu disimpan sekaligus. Urutan ini dipakai
di tabel data, templat, dan kolom `data.csv` di paket. Paket yang dibuat ulang sesudah urutan berubah karena itu punya
hash yang berbeda walaupun versinya sama; paket lama tidak ditimpa.

## Riwayat

Semuanya tercatat di riwayat perubahan. Pemulihan dicatat sebagai perubahan kolom `archived_at` dari "Diarsipkan"
menjadi "Aktif".

## Batas

- Variabel, kolom, rekap, dan kegiatan yang diarsipkan belum bisa dipulihkan dari aplikasi.
- Urutan rekap dan kolom pada daftar rincian belum bisa diatur.
