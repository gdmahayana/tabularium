# Data Sintetis

Semua angka di folder ini **contoh**, bukan data resmi.

Dibuat dengan `examples/generate_dummy.py` (seed tetap), dengan nama wilayah fiktif:

- `wilayah_dummy.csv`: master wilayah hierarkis (kecamatan → desa), 12 desa
- `pkk_dummy_long.csv`: PKK, grain desa × tahun (2024, 2025). Sengaja berisi 1 anomali (K02D03/2025: binaan > kelompok) dan 1 sel kosong (K01D02/2025: kader)
- `aset_desa_dummy.csv`: dataset kedua, grain 1 aset (struktur berbeda dari PKK)
- `../tests/golden-files/pkk_messy_dummy.xlsx`: Excel berantakan untuk Spike C (judul bertingkat, sel digabung, subtotal/total berformula, 2 sheet, huruf besar tak konsisten)

Ditulis terpisah, dengan nama kecamatan dan desa asli:

- `pkk_2024_dummy.xlsx`: contoh PKK 2024 dengan ejaan tak seragam, satu sel kosong, dan baris jumlah; dipakai tes sidecar
- `wilayah_karangasem.csv`: sebagian desa di Karangasem dengan kode buatan, bukan kode Kemendagri
