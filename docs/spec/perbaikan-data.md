# Spesifikasi: perbaikan data

- **PRD:** KF-04, KF-10; permintaan pengguna 22 Des 2026
- **Status:** Diterapkan (migrasi 0012, `correction_service.rs`)

## Prinsip

1. Ada satu jalur untuk mengubah nilai yang sudah tersimpan: `correction_service::simpan`.
2. Alasan wajib. Rujukan bukti boleh kosong.
3. Nilai lama tidak hilang: `data_correction` dan `data_correction_item` menyimpan nilai lama dan baru,
   bersifat tambah-saja (dijaga trigger), dan `audit_log` tetap ditulis.
4. Status tidak pernah menerangkan data yang berbeda dari yang diperiksa.

## Akibat terhadap status

| Status sebelum perbaikan | Setelah disimpan                                            |
| ------------------------ | ----------------------------------------------------------- |
| draf                     | tetap draf                                                  |
| diperiksa, disetujui     | kembali ke draf, versi tetap                                |
| diserahkan, diterima     | buka revisi: kunci dibuka, kembali ke draf, versi naik satu |

Selain draf, operator harus menyetujui akibatnya di dialog (`buka_revisi`). Perpindahan status dan
perubahan nilai terjadi dalam satu transaksi: bila satu nilai ditolak, tidak ada yang berubah.

Impor yang menambah nilai, dan pembatalan impor, juga mengembalikan status diperiksa atau disetujui ke draf.

## Cara memperbaiki

- **Tabel isian** (Kualitas Data → Perbaiki data): wilayah × variabel, termasuk wilayah yang belum punya
  data. Perubahan ditampung, ditinjau (lama → baru), lalu disimpan sekaligus dengan satu alasan.
- **Impor ulang:** nilai berkas yang berbeda dari yang tersimpan tidak ditimpa, tetapi ditawarkan sebagai
  perbaikan dengan dialog yang sama.

Sel yang dikosongkan dicatat sebagai `kosong`, bukan nol dan bukan dihapus. "Tidak berlaku" dan "Tidak
diketahui" bisa diketik. Indikator yang memakai data itu dihitung ulang setelah disimpan.

## Belum

- Snapshot penuh per versi yang diserahkan (ADR-0003); nilai lama saat ini dibaca dari riwayat perbaikan.
