# Spesifikasi: profil instansi

- **Sumber:** permintaan pengguna 27 Des 2026, supaya aplikasi bisa dipakai instansi lain
- **Status:** Diterapkan (`institution_service.rs`, menu Profil instansi). Tanpa migrasi.

## Isian

Nama instansi dan daerah wajib. Nama singkat, jabatan penyetuju data, alamat, logo, dan tulisan kop boleh kosong.
Tulisan kop dan penerbit yang kosong disusun dari nama dan daerah: "PEMERINTAH KABUPATEN CONTOH", "DINAS CONTOH".

## Dipakai di

| Tempat                         | Yang diambil                                    |
| ------------------------------ | ----------------------------------------------- |
| Menu samping dan judul bawaan  | Nama singkat, atau nama                         |
| Kegiatan statistik baru        | Penyelenggara, alamat, dan cakupan wilayah      |
| Catat persetujuan              | Jabatan penyetuju                               |
| Metadata dataset               | Usulan pengompilasi untuk sumber aplikasi desa  |
| Pemasangan dataset Indeks Desa | Penyelenggara dan pengompilasi di metadata awal |
| Publikasi                      | Kop, logo, dan penerbit                         |

Semuanya isian awal yang masih bisa diganti di tempatnya, kecuali kop. Mengubah profil tidak mengubah kegiatan,
metadata, atau persetujuan yang sudah tersimpan.

## Sebelum diisi

- Tidak ada nama instansi bawaan. Menu samping menampilkan tautan "Isi Profil instansi".
- Daerah diusulkan dari daftar wilayah bila hanya ada satu kabupaten/kota.
- Kop yang dulu disimpan per perangkat di halaman Publikasi menjadi isian awal, dan tetap dipakai sampai profil disimpan.

## Penyimpanan

Satu JSON di `app_config` (kunci `institution_profile`), jadi ikut cadangan. Setiap isian yang berubah tercatat di
Riwayat perubahan. Untuk logo hanya dicatat bahwa gambarnya berubah. Logo berupa PNG atau JPG, paling besar 1 MB.

## Batas

- Satu profil per database.
- Sebutan "Walidata Pendukung" dan "Walidata (Diskominfo)" pada langkah persetujuan masih tetap.
- Lembar Input SDI masih menjumlahkan satu kabupaten/kota, dan contoh pemetaannya data PKK.
