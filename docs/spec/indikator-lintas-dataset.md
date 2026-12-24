# Spesifikasi: indikator lintas dataset dan jumlah baris daftar acuan

- **Sumber:** permintaan pengguna 22 Des 2026 (indikator PKK seharusnya bisa memakai dataset kode wilayah)
- **Status:** diterapkan (migrasi 0018, `indicator_service.rs`, `ref_list_service.rs`, `format-indikator.ts`)

## Bilangan dalam rumus

Setiap alias di rumus berasal dari salah satu sumber berikut. Satu indikator boleh mencampur keduanya.

| Sumber                     | Contoh                                   | Tabel                  |
| -------------------------- | ---------------------------------------- | ---------------------- |
| Variabel dari dataset mana | dasawisma aktif (PKK), kader (posyandu)  | `indicator_variable`   |
| Jumlah baris daftar acuan  | banyaknya desa di kecamatan itu, sekolah | `indicator_unit_count` |

Yang bisa dihitung dari daftar wilayah: desa dan kelurahan, desa saja, kelurahan saja, atau kecamatan. Pengguna
memilihnya karena pembagi tiap data berbeda: PKK mencakup kelurahan, Indeks Desa tidak. Daftar buatan (OPD,
sekolah) dihitung semua barisnya.

## Cara hitung siap pakai

Formulir menawarkan Persentase, Jumlah, Rata-rata, dan Rumus sendiri. Pilihannya tidak disimpan: aplikasi menyusun
rumusnya, lalu mengenalinya lagi saat indikator dibuka (`kenaliCara`). Rumus lama yang artinya sama tidak ditulis
ulang, jadi menyimpan tanpa perubahan tidak dicatat sebagai pergantian cara hitung. Alias disebut "nama pendek" di
layar dan hanya tampil pada Rumus sendiri.

## Aturan hitung

- Hitungan mengikuti wilayah yang sedang dihitung: per kecamatan, hanya baris di kecamatan itu. Daftar yang
  dihubungkan ke wilayah dihitung menurut hubungannya.
- Semua baris yang **masih berlaku sekarang** dihitung, termasuk yang belum mengirim data. Periode lama yang
  dihitung ulang memakai isi daftar sekarang, karena tanggal nonaktif mencatat kapan operator mengubah daftar,
  bukan kapan wilayahnya berubah.
- Nol berarti memang tidak ada (kecamatan tanpa kelurahan). Kosong berarti tidak bisa dihitung: daftarnya belum
  berisi, tidak sepadan, atau wilayahnya lebih rinci daripada yang dihitung.
- Bila salah satu dataset belum punya data pada periode itu, hasilnya kosong.
- Minimal satu variabel dataset wajib ada, karena periode dan waktu hitung berasal dari dataset.

## Kapan dihitung

- Setelah impor atau perbaikan di dataset mana pun yang dipakai.
- Setelah indikator dibuat atau cara hitungnya diubah, untuk semua periode yang sudah punya data.
- Setelah isi daftar acuan berubah: trigger di 0018 menandai hasil usang, lalu dihitung ulang.

## Mengganti cara hitung

Cara hitung berlaku untuk semua periode, jadi hasil tahun lama ikut berubah. Sebelum disimpan, dialog menampilkan
periode yang hasilnya berbeda (hasil keseluruhan lama dan baru, serta status datanya), dan memperingatkan bila hasil
menjadi kosong atau datanya sudah disetujui atau diserahkan. Angkanya didapat dengan menjalankan perubahan itu lalu
membatalkannya.

- Alasan wajib. Rumus, bilangan, dan semua hasil lama yang berubah ditulis ke `audit_log` dalam satu transaksi dengan
  perubahannya, dan tampil sebagai satu peristiwa di Riwayat perubahan.
- Status periode tidak ikut berubah, karena datanya sendiri tidak berubah.
- Mengubah nama, satuan, atau definisi juga tercatat, tanpa alasan.
- Indikator lintas dataset muncul di tab riwayat dataset dari bilangan pertamanya.

## Data lama

Migrasi 0018 hanya menambah tabel dan trigger. Indikator yang memakai variabel seperti `jumlah_desa_kelurahan`
tetap dihitung dengan cara lama sampai pengguna menggantinya sendiri.
