# Spesifikasi: metadata MS-Keg, MS-Var, MS-Ind

- **PRD:** KF-11 sampai KF-14
- **Dasar:** Peraturan BPS 5/2020 (juknis metadata statistik), Peraturan BPS 10/2023 (standar data statistik)
- **Status:** Rancangan. Daftar isian harus dicocokkan dengan formulir aplikasi metadata BPS sebelum migrasi ditulis
  (pertanyaan terbuka PRD nomor 1).

## Keadaan sekarang

| Entitas     | Kolom yang sudah ada                                                                                                                                   |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `variable`  | `name`, `code`, `concept`, `definition`, `data_type`, `unit`, `is_required` (antarmuka hanya mengisi `definition`; `concept` tidak pernah terisi)      |
| `indicator` | `code`, `name`, `definition`, `interpretation`, `unit`, `formula`, `aggregation_rule`, `method_version`, variabel pembangun lewat `indicator_variable` |
| MS-Keg      | Belum ada                                                                                                                                              |

## Isian yang ditambahkan

**MS-Var** (tabel `variable` atau tabel pendamping `variable_metadata`):
alias, referensi pemilihan, referensi waktu, klasifikasi isian, aturan validasi tertulis (diturunkan dari
`validation_rule`), kalimat pertanyaan, dapat diakses umum (ya/tidak).

**MS-Ind** (tabel pendamping `indicator_metadata`, dibuat di migrasi 0009; diisi untuk indikator bawaan
Indeks Desa, ditampilkan di menu Indikator, belum bisa diubah lewat antarmuka; ukuran ditambah `selisih`):
konsep, ukuran (`jumlah`, `persentase`, `rasio`, `indeks`, `rata_rata`), klasifikasi penyajian,
komposit (ya/tidak), indikator pembangun, level estimasi (`kabupaten`, `kecamatan`, `desa`), kumulatif
(ya/tidak), kegiatan penghasil (FK ke `statistical_activity`).

**MS-Keg** (tabel baru `statistical_activity`):
judul, tahun, jenis kegiatan (bawaan: kompilasi produk administrasi), penyelenggara, penanggung jawab,
tujuan, cakupan wilayah (bawaan 51.07), frekuensi, jadwal, metode pengumpulan, sarana pengumpulan, unit
observasi, daftar variabel (dari dataset yang dipayungi). Dataset mendapat kolom `activity_id`.

**Rujukan Daftar Data** pada `dataset`: `data_list_year`, `data_list_ba_number`, `data_list_ba_date`.

## Pemeriksaan kaidah nama (KF-12)

Peringatan (bukan galat) bila:

- nama indikator tidak diawali ukuran: Jumlah, Persentase, Rasio, Indeks, Rata-rata;
- nama memuat singkatan yang terdaftar (mis. PKK, BUMDes) tanpa kepanjangan di definisi;
- ukuran sama dengan satuan (mis. ukuran persentase dengan satuan "persen" boleh; ukuran jumlah dengan satuan "jumlah" tidak).

Daftar ukuran dan singkatan disimpan sebagai data referensi, bukan di kode.

## Kelengkapan

Setiap entitas punya status kelengkapan metadata (lengkap/belum) yang dihitung dari isian wajib.
Dataset-periode tidak bisa pindah ke `diperiksa` bila metadata variabel atau indikatornya belum lengkap.

## Ekspor

- XLSX dengan satu sheet per jenis (MS-Keg, MS-Var, MS-Ind), urutan kolom mengikuti formulir BPS.
- JSON dengan struktur yang sama, untuk arsip dan pertukaran.
