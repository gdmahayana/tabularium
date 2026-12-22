# Spesifikasi: dataset umum dan daftar acuan

- **Sumber:** permintaan pengguna 22 Des 2026 (Tabularium untuk segala jenis data, kode wilayah tidak wajib)
- **Status:** Tahap 1 diterapkan (migrasi 0014, `ref_list_service.rs`, `entry_service.rs`)
- **Keputusan:** `docs/adr/0004-daftar-acuan.md`

## Satu baris mewakili apa

Setiap dataset memilihnya saat dibuat di Katalog Data. Pilihan tidak bisa diganti sesudahnya, karena
nilai yang sudah masuk menunjuk ke baris daftar itu.

| Pilihan       | Contoh                       | `list_id` | `row_level`          |
| ------------- | ---------------------------- | --------- | -------------------- |
| Wilayah       | Indeks Desa                  | 1         | `desa` / `kecamatan` |
| Daftar buatan | Rekap pegawai per OPD        | > 1       | `item`               |
| Tanpa acuan   | Pagu anggaran satu kabupaten | 0         | `total`              |

Daftar buatan dipakai bersama oleh banyak dataset. Setiap daftar punya satu baris total ("Semua OPD")
sebagai induk, sehingga penjumlahan indikator berlaku sama seperti desa ke kecamatan ke kabupaten.

## Memasukkan data

- **Berkas** Excel (`.xlsx`) atau CSV (pemisah `;`, `,`, atau tab). Kolom yang kode atau namanya sama dengan
  variabel dipetakan sendiri; sisanya dipilih operator.
- **Periode** bisa satu untuk semua baris atau diambil dari sebuah kolom. Tiap periode menjadi satu sesi
  dan satu batch. Bila satu periode gagal, periode sebelumnya tetap tersimpan dan bisa dibatalkan.
- **Nama baris** harus sama persis setelah huruf besar, spasi, dan tanda baca diabaikan. Nama yang mirip tidak
  ditebak. Untuk daftar buatan, nama yang belum ada bisa ditambahkan dari hasil validasi.
- **Isi langsung** (Template dan Impor) hanya menambah nilai yang belum ada. Mengubah nilai tersimpan tetap
  lewat perbaikan data yang beralasan (`perbaikan-data.md`).
- Sel kosong berarti belum ada nilai, bukan nol. Teks di kolom teks disimpan apa adanya.

## Indikator, dasbor, dan paket

- Indikator dihitung hanya untuk daftar yang dipakai variabelnya. Bila variabelnya berasal dari beberapa
  daftar, misalnya pegawai per penduduk, hasilnya hanya ada di total.
- Dasbor memakai nama daftarnya: "per OPD". Data tanpa acuan tidak punya grafik rincian.
- Tabel data di paket serah data berkolom wilayah hanya untuk dataset wilayah.

## Pembaruan database

Migrasi 0014 membangun ulang `ref_unit`. Sebelum migrasi apa pun dijalankan, aplikasi menyalin database ke
folder cadangan; bila salinan gagal, database tidak disentuh. Isi semua tabel dibandingkan sebelum dan sesudah
(jumlah baris dan SHA-256) dan kunci asing diperiksa; perbedaan membatalkan migrasi.

## Batas Tahap 1

- Satu daftar hanya satu tingkat. Mengganti nama, menonaktifkan, dan memperbarui daftar dari Excel ada di Tahap 2.
- Rujukan wilayah bawaan masih Karangasem; rujukan nasional ada di Tahap 2.
- Data yang barisnya bebas (daftar aset) ada di Tahap 3, dan data per orang di Tahap 4 setelah perlindungan data
  pribadi siap. Sampai saat itu yang dicatat rekapnya saja.
- Berkas dengan judul kolom bertingkat atau periode yang berjajar ke samping harus dirapikan dulu.
