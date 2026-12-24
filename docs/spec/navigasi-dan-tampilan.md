# Spesifikasi: navigasi dan fondasi tampilan

- **Rujukan:** dokumen "Tahapan perbaikan dan audit UI/UX" (17 Des 2026), temuan T-01 sampai T-24
- **Status:** Disetujui pengguna (susunan menu baru, termasuk penghapusan menu Integrasi Data)

## Susunan menu

Menu mengikuti empat tahap siklus Satu Data Daerah.

| Kelompok       | Item                                 | Asal                              |
| -------------- | ------------------------------------ | --------------------------------- |
| (atas)         | Beranda                              | Ringkasan                         |
| Perencanaan    | Katalog                              | Katalog Data                      |
| Perencanaan    | Kegiatan statistik (MS-Keg)          | sudah ada                         |
| Perencanaan    | Indikator                            | Intelijen Statistik               |
| Pengumpulan    | Templat dan impor                    | Pengumpulan Data                  |
| Pemeriksaan    | Kualitas Data                        | Kualitas Data (segera hadir)      |
| Pemeriksaan    | Persetujuan, Revisi                  | baru, tahap 3                     |
| Penyebarluasan | Paket serah data                     | sudah ada                         |
| Penyebarluasan | Lembar Input SDI, Registri pengajuan | Lembar Input SDI                  |
| (bawah)        | Riwayat perubahan                    | Verifikasi & Audit (segera hadir) |
| (bawah)        | Wilayah dan referensi                | baru (baca saja)                  |
| (bawah)        | Cadangan dan pengaturan              | Pengaturan                        |

Katalog memuat semua data. Daftar acuan, termasuk wilayah, tampil di sana dengan penanda "Acuan" dan dikelola dari
halamannya sendiri (permintaan pengguna 22 Des 2026).

Menu Integrasi Data dihapus. Item yang halamannya belum ada ditampilkan redup dengan keterangan tahap
rilisnya, bukan halaman "segera hadir" kosong. Rute pengalih lama (`/impor`, `/indikator`, `/pemetaan`, `/sdi`) dihapus.

## Fondasi tampilan

- **Token** dalam `src/app.css`: warna (permukaan, teks, garis, utama, bahaya, sukses, peringatan, info), jarak, radius, ukuran huruf. Tidak ada warna langsung di komponen.
- **Komponen bersama** di `src/lib/ui/`: `Button` (utama, kedua, bahaya, teks), `Field` (label terhubung, bantuan, pesan galat), `DataTable` (kepala menempel, baris dapat difokus papan ketik), `StatusBadge`, `ConfirmDialog` (menggantikan `confirm()`/`alert()`, bisa meminta alasan), `Stepper`, `EmptyState`, `Tabs` (peran ARIA tab).
- **Label** semua kode lewat satu kamus `src/lib/labels.ts` (status, tipe periode, tingkat wilayah, tipe data, aksi audit, status nilai).
- **Warna status siklus:** draf abu-abu, diperiksa kuning, disetujui biru, diserahkan ungu, diterima hijau, dikembalikan merah.
- **Ikon** garis seragam menggantikan emoji; pustaka berlisensi MIT atau ISC (aturan keras nomor 9, dicatat alasannya).
- **Format** angka gaya Indonesia (1.234,5) dan tanggal Indonesia, satu fungsi bersama.
- **Pesan galat** bahasa Indonesia sederhana dengan langkah perbaikan; teks galat mentah hanya di detail yang bisa dibuka.
- **Isian belum disimpan:** komponen berisian mendaftar lewat `jagaIsian` (`src/lib/belum-simpan.svelte.ts`). Pindah menu, tab, atau pilihan menanyakan dulu sebelum isiannya dibuang.
- **Tempel dari Excel:** tabel isian menyebar beberapa sel ke kanan dan ke bawah (`src/lib/tempel.ts`). Angka yang mengandung spasi atau tab ditolak, tidak digabung.
- **Nomor baris dan kolom** dalam pesan impor mengikuti berkas yang dilihat operator: nomor baris Excel dan judul kolomnya.
- **Istilah:** satu sebutan untuk satu hal. Katalog, templat, cadangan, berkas, lembar. "Impor susunan dataset" untuk isian dataset dan variabelnya, "Impor data" untuk nilainya. Judul kolom di berkas Excel tidak ikut diganti supaya berkas lama tetap terbaca.
- **Tabel data:** judul kolom dan kolom nama menempel, angka rata kanan, teks rata kiri, nama baris bisa dicari. Halaman dataset membuka tab Data bila sudah ada datanya.
- **Enter** di tabel isian pindah ke sel di bawahnya, Shift+Enter ke atas (`src/lib/pindah-sel.ts`).
- **Hasil pemeriksaan impor** dan tombol impornya ada di satu layar.
- **Perlu dikerjakan** di Beranda memuat langkah yang belum selesai untuk dataset dan tahun yang dibuka, satu tombol per langkah, lalu dataset lain yang periode terbarunya belum selesai. Daftar hilang bila tidak ada yang tersisa dan tidak ikut diekspor. Isinya dari `src/lib/langkah-kerja.ts`.
- **Beranda tanpa dataset** menampilkan tiga langkah awal: daftar wilayah (boleh dilewati), dataset, data.
- **Tahun** di Beranda dan pembanding publikasi hanya dari periode dataset yang sedang dibuka.
- Mode gelap belum; token disiapkan agar bisa ditambahkan.

## Urutan irisan tahap 2

1. Bug: T-10 (Ringkasan), T-19 (ganti sheet), T-20 (nomor baris Excel), T-22 (konfirmasi dan galat Batalkan Impor).
2. Kamus label (T-05) dan format angka/tanggal.
3. Token dan komponen bersama (T-06, T-07, T-08, T-09).
4. Navigasi baru dan penghapusan rute lama (T-01 sampai T-04).
5. Penerapan komponen ke halaman yang ada (T-15, T-16, T-21, T-23).

Setiap irisan disertai tangkapan layar sebelum dan sesudah.
