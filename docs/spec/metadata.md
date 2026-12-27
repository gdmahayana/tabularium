# Spesifikasi: metadata MS-Keg, MS-Var, MS-Ind

- **PRD:** KF-11 sampai KF-14
- **Dasar:** Peraturan BPS 5/2020 (juknis metadata statistik), Peraturan BPS 10/2023 (standar data statistik)
- **Dasar tambahan:** UU 28/2026 Pasal 23 sampai 25 (klaster, klasifikasi, jenis data) dan Pasal 53 (isi metadata)
- **Status:** Diterapkan (migrasi 0013). Isian MS-Keg, MS-Var, dan MS-Ind mengikuti formulir Peraturan BPS 5/2020;
  format nasional dari PP pelaksana UU 28/2026 belum terbit.

## Tabel

| Tabel                  | Isi                                                                                                                                |
| ---------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `ref_metadata_option`  | Pilihan klaster, klasifikasi, jenis data, cara pengumpulan, ukuran, dan daftar singkatan. Berubah lewat migrasi, bukan lewat kode. |
| `statistical_activity` | MS-Keg. Satu kegiatan bisa memayungi banyak dataset.                                                                               |
| `dataset_metadata`     | Penandaan UU 28/2026, produsen, pengompilasi, jadwal, kegiatan, dan rujukan Daftar Data.                                           |
| `variable_metadata`    | Isian MS-Var yang belum ada di `variable`.                                                                                         |
| `indicator_metadata`   | MS-Ind (migrasi 0009), kini dengan ukuran dari `ref_metadata_option`.                                                              |

Setiap perubahan isian dataset, kegiatan, dan variabel tercatat di audit per kolom.

Catatan isian:

- Klaster memuat enam pilihan Pasal 23 ditambah "Belum ada klaster yang sesuai", karena rinciannya
  menunggu peraturan pemerintah.
- Blok rancangan sampel MS-Keg tidak disediakan, karena kegiatan DPMD adalah kompilasi.
- Isian "kumulatif" tidak ada di formulir MS-Ind Peraturan BPS 5/2020, jadi tidak ditambahkan.
- Tahun kegiatan, alias, referensi pemilihan, dan referensi waktu boleh kosong. Saat diekspor nilainya
  mengikuti periode data, kode variabel, sumber dataset, dan periode data.
- Produsen dan pengompilasi diusulkan otomatis bila sumbernya Prodeskel, Siskeudes, atau SID: produsen
  pemerintah desa, pengompilasi instansi di `profil-instansi.md` (keputusan pengguna 21 Des 2026). Pengguna tetap yang menyimpan.

## Klasifikasi terbatas dan tertutup

Data berklasifikasi terbatas atau tertutup tidak masuk Lembar Input SDI, lembar input portal di paket, dan
publikasi. Indikator yang memakai salah satu dataset seperti itu ikut dibatasi. Klasifikasi yang belum diisi
tidak membatasi, tetapi metadatanya belum lengkap.

## Pemeriksaan kaidah nama (KF-12)

Peringatan (bukan galat) bila:

- nama indikator tidak diawali ukuran: Jumlah, Persentase, Rasio, Indeks, Rata-rata;
- nama memuat singkatan yang terdaftar (mis. PKK, BUMDes) tanpa kepanjangan di definisi;
- ukuran sama dengan satuan (mis. ukuran persentase dengan satuan "persen" boleh; ukuran jumlah dengan satuan "jumlah" tidak).

Daftar ukuran dan singkatan disimpan sebagai data referensi, bukan di kode.

Peringatan tampil sebagai saran di tab Metadata dan di laporan pemeriksaan. Saran tidak menghalangi, karena
nama indikator RPJMD ditetapkan dengan Perda.

## Kelengkapan

Kelengkapan dihitung dari isian wajib dataset, kegiatannya, variabelnya, dan indikator yang memakainya.
Dataset-periode tidak bisa pindah ke `diperiksa` dan paket tidak bisa dibuat selama masih ada yang kurang.

## Ekspor

Metadata diekspor sebagai bagian paket serah data (`paket-serah-data.md`):

- XLSX: sheet Dataset, MS-Keg, MS-Var, MS-Ind, dan Riwayat.
- JSON dengan isi yang sama, karena UU 28/2026 Pasal 53 meminta metadata yang bisa dibaca mesin.
