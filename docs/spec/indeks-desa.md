# Spesifikasi: dataset Indeks Desa dan status desa

- **Status:** Diterapkan sebagian (dataset, ambang, ringkasan, pemeriksaan status). Antarmuka menyusul.
- **Rujukan utama (keputusan pengguna 19 Des 2026):** lampiran Kepmendesa PDT tentang Status Kemajuan dan
  Kemandirian Desa, yaitu No. 343/2025 (status 2025) dan No. 728/2026 (status 2026).
- **Ambang status:** Permendesa PDTT 9/2024 tentang Indeks Desa, Pasal 26 dan Lampiran bagian 3.

## Ambang status (tabel `ref_village_status`, migrasi 0008)

| Kode                | Status            | Nilai Indeks Desa (≤ ID ≤) |
| ------------------- | ----------------- | -------------------------- |
| `sangat_tertinggal` | Sangat Tertinggal | 0,00 sampai 49,48          |
| `tertinggal`        | Tertinggal        | 49,49 sampai 57,38         |
| `berkembang`        | Berkembang        | 57,39 sampai 69,34         |
| `maju`              | Maju              | 69,35 sampai 79,62         |
| `mandiri`           | Mandiri           | 79,63 sampai 100           |

- Skor dibulatkan ke dua desimal sebelum dibandingkan, seperti di lampiran Kepmen. Dengan pembulatan itu
  setiap skor 0-100 masuk tepat satu status (diuji untuk 10.001 nilai).
- Ambang tidak bisa diubah lewat aplikasi (trigger menolak UPDATE dan DELETE). Bila peraturan berubah,
  buat migrasi baru yang menambah ambang berikut masa berlakunya.

## Dataset bawaan "Indeks Desa"

Sejak migrasi 0015 dataset ini dipasang atas permintaan dari Katalog Data, untuk daftar wilayah yang dipilih.
Database yang sudah memilikinya tidak berubah.

- Dibuat saat dipasang (batch `sistem`, tercatat di audit), id disimpan di `app_config`
  dengan kunci `dataset_bawaan.indeks_desa`. Bila pengguna sudah punya dataset lain bernama sama, dataset
  itu tidak disentuh dan aplikasi meminta pengguna mengganti namanya.
- Periode tahunan, satu baris = satu desa per tahun. Kelurahan tidak diukur Indeks Desa.
- Variabel (urutan kolom lampiran Kepmen): `dimensi_layanan_dasar`, `dimensi_sosial`, `dimensi_ekonomi`,
  `dimensi_lingkungan`, `dimensi_aksesibilitas`, `dimensi_tata_kelola`, `skor_indeks_desa` (persen, dua
  desimal), `status_indeks_desa` (kategori).
- Repo hanya berisi definisi. Angka resmi diimpor pengguna per tahun dari berkas lampiran Kepmen
  (aturan keras 7: tidak ada data nyata di repo).

## Persentase Desa Mandiri

`ringkasan_status(dataset, periode, wilayah)` menghitung jumlah dan persen desa per status.

- Penyebut = desa (bukan kelurahan) di wilayah itu yang punya status pada periode tersebut.
- Desa tanpa status dan teks status yang tidak dikenali dilaporkan terpisah, tidak dihitung nol.
- Periode tanpa data menghasilkan persen kosong, bukan 0%.
- Teks status dikenali tanpa memedulikan huruf besar dan awalan "Desa" (mis. `MANDIRI`, `Desa Maju`).

## Pemeriksaan status terhadap skor

`periksa_status(dataset, periode, wilayah)` melaporkan desa yang status tercatatnya tidak sesuai ambang
Pasal 26, statusnya kosong padahal skor terisi, atau sebaliknya.

## Indikator bawaan (migrasi 0009)

Didaftarkan saat aplikasi dibuka bila kodenya belum ada; indikator yang sudah ada (termasuk yang diubah
pengguna) tidak disentuh. Semua dihitung per tahun untuk setiap wilayah dan disajikan untuk kabupaten
dan kecamatan. Masing-masing punya MS-Ind (tabel `indicator_metadata`).

| Kode                                    | Nama                                                                     | Rumus                                |
| --------------------------------------- | ------------------------------------------------------------------------ | ------------------------------------ |
| `indeks_desa_jumlah_<status>` (5)       | Jumlah Desa Mandiri / Maju / Berkembang / Tertinggal / Sangat Tertinggal | banyaknya desa berstatus itu         |
| `indeks_desa_persen_<status>` (5)       | Persentase Desa Mandiri / ... (Mandiri = indikator RPJMD)                | jumlah status ÷ desa berstatus × 100 |
| `indeks_desa_rata_rata_nilai`           | Rata-rata Nilai Indeks Desa                                              | Σ nilai ÷ desa bernilai              |
| `indeks_desa_rata_rata_dimensi_<d>` (6) | Rata-rata Skor Dimensi ... Indeks Desa                                   | Σ skor ÷ desa berskor                |
| `indeks_desa_selisih_rata_rata_nilai`   | Selisih Rata-rata Nilai Indeks Desa terhadap Tahun Sebelumnya            | rata-rata t − rata-rata t−1          |

Mesin indikator diperluas: setiap variabel pembangun punya cara hitung (`sum`, `count`, `count_text`
dengan teks yang dihitung) dan pergeseran periode (0 atau tahun sebelumnya). Wilayah tanpa data sama
sekali tetap kosong; wilayah berdata tanpa desa berstatus tertentu bernilai nol sebenarnya. Perubahan data
tahun t−1 menandai hasil selisih tahun t usang.

## Tauri Commands

`cmd_daftar_status_desa`, `cmd_siapkan_dataset_indeks_desa`, `cmd_ringkasan_status_desa`,
`cmd_periksa_status_desa` (wrapper di `src/lib/api.ts`, grup `indeksDesa`), dan
`cmd_ambil_metadata_indicator` (MS-Ind, grup `indicator`).

## Belum dikerjakan

- Halaman antarmuka (ringkasan per kecamatan, daftar pemeriksaan).
- Validasi silang isian lain terhadap Kepmen (lihat `validasi-silang.md`).
- Mengubah MS-Ind lewat antarmuka (saat ini hanya ditampilkan).
