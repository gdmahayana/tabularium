# Spesifikasi: baris bebas dan rekap otomatis

- **Sumber:** permintaan pengguna 22 Des 2026 (Tabularium untuk segala jenis data, termasuk aset)
- **Status:** Diterapkan (migrasi 0016, `record_column_service.rs`, `record_service.rs`, `recap_service.rs`,
  `record_quality.rs`)
- **Keputusan:** `docs/adr/0005-baris-bebas.md`

## Kapan dipakai

Saat setiap baris adalah satu barang, kegiatan, atau kejadian, dan bukan satu baris daftar acuan. Dipilih di
Katalog Data sebagai "Daftar rincian" dan tidak bisa diganti sesudahnya. Pengguna menulis sebutan satu baris
("barang") dan memilih rekapnya dirinci menurut daftar apa, atau tidak dirinci.

Data per orang belum boleh dimasukkan: perlindungan data pribadinya baru ada di Tahap 4. Kolom berjudul seperti
NIK atau nomor HP diberi peringatan saat impor dan tidak dipilih secara bawaan. Aplikasi tidak bisa mencegahnya.

## Kolom

- Tipe: teks, bilangan bulat, bilangan desimal, tanggal, ya/tidak, atau pilihan dari daftar acuan.
- **Pengenal** (opsional, satu kolom) tidak boleh kosong atau kembar dalam satu periode, misalnya nomor register.
- **Rincian rekap** dibuat sendiri bila rekapnya dirinci, dan wajib terisi.
- Tipe kolom yang sudah berisi tidak bisa diganti, kecuali bilangan bulat menjadi desimal.
- Mengarsipkan kolom tidak menghapus isinya. Kolom yang dipakai rekap atau menjadi pengenal tidak bisa diarsipkan.

## Impor

1. Judul kolom berkas dipasangkan ke kolom dataset. Impor pertama mengusulkan kolom baru beserta tipenya.
   "Nilai (Rp)" menjadi kolom Nilai bersatuan Rp.
2. Baris yang dikira jumlah atau catatan kaki disebutkan dan bisa diikutkan, karena nama barang seperti
   "Total Station" juga diawali kata Total.
3. Tinjauan menunjukkan baris baru, berubah, sama, dan tidak ada lagi, serta galat dengan nomor baris berkas.
   Satu galat menahan seluruh berkas.
4. Baris baru selalu ditambahkan. Baris yang berubah diperbarui dan baris yang hilang dihapus hanya bila dipilih,
   dengan alasan. Sel kosong berarti tidak disebut, jadi nilai lama dipertahankan.
5. Impor bisa dibatalkan seluruhnya selama baris-barisnya belum diubah lagi.

Tanpa pengenal, hanya baris yang sama di semua kolom berkas yang dianggap sama. Baris yang diubah masuk sebagai
baris baru dan baris lamanya tampak hilang.

## Rekap

Rekap adalah banyaknya baris atau jumlah satu kolom angka, boleh disaring menurut isi satu kolom. Setiap rekap
menjadi satu variabel dan satu indikator, lalu dihitung ulang setiap kali baris berubah.

| Keadaan satu kelompok, misalnya satu OPD        | Hasil                                                  |
| ----------------------------------------------- | ------------------------------------------------------ |
| Belum punya baris                               | Tidak ada nilai                                        |
| Punya baris, tidak ada yang memenuhi saringan   | 0                                                      |
| Ada yang memenuhi, tetapi kolom angkanya kosong | Tidak ada nilai                                        |
| Sebagian kolom angkanya kosong                  | Jumlah yang terisi, dengan peringatan di Kualitas Data |

Rekap baru hanya dihitung untuk periode berstatus Draf. Periode lain dihitung saat kembali ke Draf.

## Status dan jejak perubahan

Mengubah data yang sudah diperiksa atau lebih mengembalikannya ke Draf, sama seperti `perbaikan-data.md`, dan
harus disetujui operator. Isi baris sebelum dan sesudah tercatat di audit.

## Pemeriksaan

Aturan standarnya bisa dinyalakan atau dimatikan, tetapi tidak diubah. Satu temuan merangkum semua baris yang
bermasalah dan menyebut paling banyak lima.

| Kode      | Yang diperiksa                                          | Tingkat    |
| --------- | ------------------------------------------------------- | ---------- |
| `wajib`   | Kolom wajib yang kosong                                 | Galat      |
| `direkap` | Kolom yang dijumlahkan rekap tetapi kosong              | Peringatan |
| `ejaan`   | Isi yang hanya beda huruf besar, spasi, atau tanda baca | Peringatan |
| `kembar`  | Baris yang sama persis, bila tidak ada pengenal         | Peringatan |
| `negatif` | Angka negatif                                           | Peringatan |
| `acuan`   | Isian dari daftar acuan yang sudah dinonaktifkan        | Peringatan |
| `hilang`  | Pengenal di periode sebelumnya yang tidak ada lagi      | Peringatan |

Cakupan tidak diperiksa, karena kelompok tanpa baris belum tentu terlewat.

## Paket serah data

Data berklasifikasi terbuka menyertakan `daftar-baris.csv` dan lembar "Daftar baris". Data terbatas atau tertutup
hanya memuat rekapnya.

## Batas

- Satu baris hanya punya satu rincian rekap, dan rekap memakai satu saringan.
- Semua baris satu periode dibaca ke memori. Dengan 20.000 baris tiruan, impor sekitar 3 detik.
