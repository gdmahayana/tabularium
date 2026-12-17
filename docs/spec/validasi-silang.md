# Spesifikasi: validasi silang dan halaman Kualitas Data

- **PRD:** KF-07 sampai KF-10
- **Status:** Rancangan

## Masalah sekarang

`validation_service.rs` hanya menjalankan aturan yang ditanam di kode (kelengkapan, tipe angka, nilai
negatif) dan hanya atas baris staging saat impor. Tabel `validation_rule` sudah ada tetapi tidak dibaca.
Temuan data 2025 (satu kecamatan tercatat 7 dari 8 desa; persentase dihitung dari penyebut yang salah)
akan lolos.

## Jenis aturan

| kind            | Parameter (`params_json`)                                            | Contoh                                       |
| --------------- | -------------------------------------------------------------------- | -------------------------------------------- |
| `completeness`  | `{}`                                                                 | Variabel wajib tidak boleh kosong            |
| `validity`      | `{"min":0,"max":100}`                                                | Persentase 0–100                             |
| `coverage`      | `{"level":"desa","scope":"51.07"}`                                   | Setiap desa/kelurahan di rujukan punya baris |
| `sum_equals`    | `{"total":"var_a","parts":["var_b","var_c"]}`                        | Total = jumlah rincian                       |
| `ratio_bound`   | `{"num":"var_a","den":"var_b"}`                                      | Pembilang ≤ penyebut                         |
| `cross_dataset` | `{"variable":"kode","other_dataset":"kode","other_variable":"kode"}` | Jumlah desa sama di dua dataset              |
| `period_change` | `{"max_change_pct":50}`                                              | Perubahan ekstrem dibanding periode lalu     |

`severity` tetap `warning` atau `fail`. Aturan berversi; hasil validasi menyimpan versi aturan yang dipakai.

## Perilaku

- Validasi bisa dijalankan saat impor (atas staging) dan kapan saja atas observasi tersimpan per dataset-periode.
- Hasil disimpan di `validation_run` dan `validation_issue` (perlu kolom `dataset_period_id` dan `rule_version`).
- Setiap peringatan butuh catatan tindak lanjut sebelum status bisa pindah ke `diperiksa`; galat harus nol.
- Pesan menyebut nama wilayah dan nomor baris Excel (bukan indeks berbasis 0).

## Halaman Kualitas Data

- Pemilih dataset dan periode; tombol "Jalankan validasi".
- Ringkasan: jumlah galat, peringatan, peringatan tanpa catatan.
- Tabel isu: wilayah, aturan, pesan, catatan tindak lanjut (bisa diisi).
- Tautan ke data wilayah yang bermasalah.

## Tes

- Golden file: data sintetis satu kecamatan dengan 7 dari 8 desa → galat `coverage`.
- Persentase 105 → galat `validity`; pembilang > penyebut → galat `ratio_bound`.
- Property test: aturan `sum_equals` lolos bila dan hanya bila total = jumlah rincian (toleransi pembulatan diatur).
