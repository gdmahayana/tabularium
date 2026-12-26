# ADR-0003: Status pemeriksaan per dataset-periode, dengan versi

- **Status:** Diusulkan
- **Tanggal:** 2026-12-17

## Konteks

Siklus Satu Data Daerah (Perbup Karangasem 12/2022) memisahkan pengumpulan, pemeriksaan, dan
penyebarluasan. Yang diperiksa, disetujui Walidata Pendukung, lalu diinput ke portal adalah data satu
periode. Skema sekarang menyimpan `dataset.status` (tidak pernah berubah karena tidak ada perintahnya) dan
`sdi_submission.status` secara terpisah. Data yang sudah diserahkan masih bisa diubah tanpa jejak versi.

## Opsi yang dipertimbangkan

1. Tetap di `dataset.status`, tambahkan perintah ubah status. Sederhana, tetapi satu dataset tidak bisa
   punya periode 2025 yang disetujui dan periode 2026 yang masih draf.
2. Tabel `dataset_period` dengan status dan versi, plus tabel transisi tambah-saja. Versi lama dibaca ulang
   dari `audit_log` per batch.
3. Seperti opsi 2, ditambah snapshot penuh nilai observasi setiap kali status menjadi `diserahkan`.

## Keputusan

Opsi 3 diusulkan. Snapshot dibuat hanya saat `diserahkan`, sehingga jumlahnya kecil (satu per versi yang
diserahkan), tetapi paket serah data versi lama bisa dibuat ulang persis tanpa merekonstruksi dari audit.
Status dan transisi mengikuti `docs/spec/status-dataset-periode.md`.

## Konsekuensi

- Migrasi baru membuat `dataset_period` dari pasangan (dataset, periode) yang sudah punya observasi.
- `dataset.status` menjadi usang; `sdi_submission` dipetakan ke transisi.
- Penulisan observasi harus memeriksa kunci periode (Rust dan trigger).
- Area berisiko: migrasi dan audit. Butuh tinjauan manusia.

## Bukti / hasil uji

- Tabel status, transisi, dan kunci diterapkan di migrasi 0010. Tes di `dataset_period_service.rs` mencakup transisi yang
  diizinkan, kunci periode, dan migrasi dari observasi lama.
- Snapshot saat `diserahkan` belum dibuat. Nilai versi lama dibaca dari riwayat perbaikan.
