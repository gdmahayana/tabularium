# Spesifikasi: data pribadi pada baris bebas

- **Sumber:** permintaan pengguna 22 Des 2026 (daftar pegawai per orang, hanya rekap yang keluar)
- **Status:** Diterapkan (migrasi 0017, `personal_service.rs`)
- **Keputusan:** `docs/adr/0006-data-pribadi.md`
- **Dasar:** Pasal 4 UU 27/2022 tentang Pelindungan Data Pribadi

## Kolom pribadi

Operator menandai kolom yang mengenali orang, misalnya nama dan NIP. Tanda ini diusulkan saat impor menurut judul
kolomnya. Akibatnya:

- Dataset menjadi Terbatas dan tidak bisa dijadikan Terbuka.
- Isi kolomnya hanya ada di tabel data. Riwayat perubahan mencatat siapa, kapan, dan kolom mana, tanpa isinya.
- Temuan Kualitas Data menyebut nomor baris, misalnya #12, yang bisa dicari di tabel data.
- Kolomnya tidak bisa menjadi saringan rekap, karena isi saringan tertulis di nama rekap.
- Tandanya tidak bisa dicabut setelah kolom berisi.

Bila kolom yang sudah berisi baru ditandai, isinya di riwayat lama diganti "(pribadi)" serta temuan dan catatan
pemeriksaan barisnya dihapus.

Kolom lain, misalnya jabatan, tetap bisa menunjuk satu orang bila digabung. Karena itu daftar per orang tidak ikut
paket sama sekali, dan ekspor Excel dari tabel data hanya menghilangkan kolom pribadi.

## Yang keluar aplikasi

| Tujuan                         | Isi                                                      |
| ------------------------------ | -------------------------------------------------------- |
| Paket serah data               | Rekap saja                                               |
| Publikasi dan Lembar Input SDI | Tidak ada, seperti dataset terbatas lainnya              |
| Ekspor Excel dari tabel data   | Baris tanpa kolom pribadi, jadi tidak bisa diimpor ulang |

Kelompok rekap berisi 1 sampai 4 orang diperingatkan di Kualitas Data dan sebelum paket dibuat. Batas lima adalah
usulan awal. Peringatan tidak menahan paket.

## Menghapus data seseorang

"Hapus data orang ini" ada di formulir Ubah baris. Kolom pribadi dan pengenal dihapus dari semua periode yang
berpengenal sama, termasuk periode terkunci. Baris tanpa identitas tetap ada, jadi rekap tidak berubah walau dihitung
ulang. Barisnya tidak bisa diubah lagi dan tidak dicocokkan saat impor ulang.

- Tanpa kolom pengenal, hanya baris yang dipilih yang dihapus datanya.
- Orang yang masih ada di berkas akan masuk lagi bila berkas itu diimpor ulang.
- Cadangan lama dan berkas Excel asli masih memuat datanya dan harus dihapus sendiri.
- "Hapus" biasa menghilangkan barisnya, sehingga rekap ikut berubah.

## Membatalkan impor

Isi asli untuk pembatalan disimpan sementara di `record_undo`. Isinya dibuang saat periode itu berubah lagi, naik dari
Draf, atau aplikasi dibuka ulang. Sesudah itu impor tidak bisa dibatalkan.

## Daftar pegawai siap pakai

Pilihan "Daftar pegawai per orang" di Katalog Data membuat kolom NIP (pengenal, pribadi), nama (pribadi), status
kepegawaian, golongan, jabatan, dan jenis kelamin, serta rekap jumlah pegawai, PNS, dan PPPK. NIK, alamat, nomor
telepon, dan gaji tidak disediakan, dan tidak dipilih secara bawaan saat impor.

NIP harus berupa teks di Excel. Excel hanya menyimpan 15 angka pertama, jadi NIP bertipe angka ditolak.

## Batas

- Database dan cadangan belum dienkripsi. Pengaturan menyarankan enkripsi disk dan tempat cadangan yang terkunci.
- Aplikasi mengusulkan tanda pribadi dari judul kolom, tetapi tidak bisa memastikan isinya.
- Alasan perubahan disimpan apa adanya. Operator diingatkan supaya tidak menulis nama di sana.
