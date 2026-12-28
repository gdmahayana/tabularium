# PRD Tabularium: alur Satu Data untuk Produsen Data

- **Status:** Disetujui pengguna (17 Desember 2026)
- **Sumber:** dokumen PRD dan analisis kesesuaian regulasi di proyek "Statistik Sektoral DPMD"
- **Terkait:** `docs/spec/` (rincian per modul), `docs/adr/0003-status-per-dataset-periode.md`, `docs/normative/README.md`

## 1. Latar dan tujuan

Tabularium adalah aplikasi desktop lokal (Tauri, Rust, SQLite) yang dipakai DPMD Kabupaten Karangasem
sebagai Produsen Data untuk mengelola statistik sektoral bidang pemerintahan desa. PRD ini menetapkan
apa yang harus dimiliki Tabularium agar setiap data yang keluar dari DPMD sudah melewati siklus Satu
Data Daerah dan membawa metadata yang diwajibkan. Analisis kesesuaian (17 Desember 2026) menemukan
4 dari 16 kewajiban terpenuhi, 6 sebagian, dan 6 belum.

**Tujuan produk**

1. Setiap dataset per periode punya status pemeriksaan yang jelas dan berjejak, dari draf sampai diterima Walidata.
2. Data yang diserahkan ke Walidata selalu sudah lolos validasi dan disetujui Walidata Pendukung.
3. Metadata MS-Keg, MS-Ind, dan MS-Var dapat diisi dan diekspor dari Tabularium, sesuai Peraturan BPS 5/2020.
4. Satu kali klik menghasilkan paket serah data: tabel data, metadata, laporan hasil pemeriksaan, dan draf berita acara.
5. Jejak proses cukup lengkap untuk dijadikan bukti EPSS (Peraturan BPS 3/2022).

**Ukuran keberhasilan**

- Daftar Data 2027 DPMD seluruhnya dikelola di Tabularium, dengan metadata lengkap untuk setiap indikator.
- Tidak ada data periode 2026 yang diserahkan ke Walidata tanpa status disetujui.
- Kesalahan seperti temuan data 2025 (jumlah desa per kecamatan tidak cocok, persentase dari penyebut
  salah) tertangkap validasi sebelum diserahkan.

## 2. Pengguna dan peran

Saat ini hanya ada satu pengguna aplikasi: operator data DPMD. Peran lain dalam Kepbup 484/HK/2022
tidak membuka Tabularium; keputusan mereka dicatat oleh operator beserta nama, tanggal, dan bukti.
Model data menyimpan peran sebagai isian tersendiri agar kelak bisa berkembang menjadi akun terpisah.

| Peran                  | Pemegang                                             | Yang dilakukan                                                                      | Sekarang                    | Kemungkinan nanti        |
| ---------------------- | ---------------------------------------------------- | ----------------------------------------------------------------------------------- | --------------------------- | ------------------------ |
| Operator Produsen Data | Staf DPMD                                            | Menyusun dataset dan metadata, mengumpulkan, memeriksa, menyiapkan paket serah data | Pengguna aplikasi           | Lebih dari satu operator |
| Walidata Pendukung     | Sekretaris DPMD                                      | Menyetujui hasil pemeriksaan sebelum data keluar dari DPMD                          | Dicatat oleh operator       | Akun peninjau            |
| Walidata               | Kepala Diskominfo                                    | Memeriksa prinsip SDI, menerima atau mengembalikan, menyebarluaskan di portal       | Keputusan dicatat           | Tidak membuka Tabularium |
| Pembina Data           | BPS Kabupaten Karangasem                             | Membina standar data dan metadata, menilai EPSS                                     | Penerima ekspor metadata    | Tidak membuka Tabularium |
| Pemberi data           | Pemerintah desa dan kelurahan (75 desa, 3 kelurahan) | Mengisi template Excel                                                              | Mengirim berkas ke operator | Di luar PRD ini          |

## 3. Ruang lingkup

**Termasuk**

- Status pemeriksaan per dataset-periode dan aturan perpindahannya.
- Validasi silang dan halaman Kualitas Data.
- Metadata MS-Keg, MS-Ind, MS-Var: pengisian, pemeriksaan kelengkapan, ekspor.
- Rujukan Daftar Data (tahun, nomor berita acara Forum SDD) pada dataset.
- Paket serah data: tabel data per desa, metadata, laporan pemeriksaan, draf berita acara.
- Profil portal Satu Data Karangasem yang dicocokkan dengan portal asli.
- Input manual dan halaman Audit yang bisa dibaca dan dicetak.

**Tidak termasuk**

- Akun berganda, login, dan hak akses per peran (cukup disiapkan di model data).
- Unggah otomatis ke portal Satu Data atau aplikasi BPS (aturan keras: tanpa fitur cloud).
- Portal publik atau formulir isian untuk desa.
- Data geospasial (pembinanya Dinas PUPRKP).
- Fitur AI di dalam produk.

## 4. Alur per tahap siklus SDD

Satu putaran berlaku untuk satu dataset pada satu periode. Status bergerak maju hanya bila syaratnya
terpenuhi, dan setiap perpindahan tercatat di audit dengan alasan.

```text
Draf ──► Diperiksa ──► Disetujui ──► Diserahkan ──► Diterima
 ▲          │                            │              │
 └──────────┴── ditolak / dikembalikan / revisi (versi baru) ┘
```

| Tahap SDD      | Status             | Yang dikerjakan                                                                                | Syarat pindah ke status berikutnya                                            |
| -------------- | ------------------ | ---------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| Perencanaan    | (sebelum ada data) | Dataset dibuat dari Daftar Data; MS-Keg, MS-Var, MS-Ind diisi; template diunduh                | Metadata wajib lengkap                                                        |
| Pengumpulan    | Draf               | Impor Excel atau input manual; validasi isian saat impor                                       | Semua desa/kelurahan dalam cakupan terisi atau diberi status kosong beralasan |
| Pemeriksaan    | Diperiksa          | Validasi silang; setiap peringatan diberi catatan; laporan pemeriksaan dicetak                 | Tidak ada galat; laporan diserahkan ke peninjau                               |
| Pemeriksaan    | Disetujui          | Operator mencatat persetujuan Sekretaris DPMD (nama, tanggal, bukti)                           | Persetujuan tercatat                                                          |
| Penyebarluasan | Diserahkan         | Paket serah data dibuat; data diinput ke portal memakai Lembar Input SDI; data periode dikunci | Bukti input portal tercatat                                                   |
| Penyebarluasan | Diterima           | Keputusan Walidata dan tautan publikasi dicatat                                                | Akhir putaran; perubahan berikutnya membuka revisi                            |

## 5. Kebutuhan fungsional

P1 wajib agar alur sah secara regulasi; P2 melengkapi keluaran; P3 memudahkan kerja.

### P1: status dan pemeriksaan

- **KF-01 Status per dataset-periode.** Status disimpan untuk pasangan dataset dan periode: draf,
  diperiksa, disetujui, diserahkan, diterima. Status tingkat dataset menjadi status turunan (aktif/diarsipkan).
- **KF-02 Aturan perpindahan.** Hanya perpindahan pada diagram yang diizinkan; setiap perpindahan wajib alasan dan tercatat di audit.
- **KF-03 Catatan persetujuan.** Perpindahan ke disetujui meminta nama peninjau, jabatan, tanggal, dan rujukan bukti.
- **KF-04 Kunci periode.** Mulai diserahkan, nilai periode itu tidak bisa diubah; perubahan lewat "buka revisi" yang mengembalikan status ke draf dan menaikkan nomor versi.
- **KF-05 Gerbang ekspor.** Lembar Input SDI dan paket serah data hanya untuk periode berstatus disetujui atau lebih; periode lain hanya ekspor "draf internal" bertanda.
- **KF-06 Satukan registri pengajuan.** Registri pengajuan digabung ke status KF-01 agar hanya ada satu sumber status.

### P1: validasi silang

- **KF-07 Aturan validasi tersimpan.** Mesin validasi membaca tabel `validation_rule`, bukan aturan yang ditanam di kode; aturan berversi.
- **KF-08 Jenis aturan baru.** Cakupan wilayah sesuai rujukan Kemendagri, jumlah rincian = total, persentase 0–100, pembilang ≤ penyebut, konsistensi antardataset, perubahan ekstrem dibanding periode lalu.
- **KF-09 Validasi kapan saja.** Validasi bisa dijalankan atas data tersimpan, bukan hanya saat impor.
- **KF-10 Halaman Kualitas Data.** Hasil validasi per dataset-periode dengan catatan tindak lanjut tiap peringatan.

### P2: metadata dan keluaran

- **KF-11 Metadata MS-Var dan MS-Ind lengkap** dengan pemeriksaan kelengkapan.
- **KF-12 Pemeriksaan kaidah nama.** Peringatan bila nama indikator tidak diawali ukuran, memuat singkatan, atau ukuran sama dengan satuan.
- **KF-13 MS-Keg.** Entitas kegiatan statistik yang memayungi banyak dataset.
- **KF-14 Rujukan Daftar Data.** Tahun daftar data serta nomor dan tanggal berita acara Forum SDD pada dataset.
- **KF-15 Paket serah data.** Tabel data per desa (CSV, XLSX) dengan kode wilayah Kemendagri, lembar metadata, laporan hasil pemeriksaan (PDF), ringkasan isi paket dengan hash tiap berkas. Paket menjadi arsip dan bahan pengisian portal; draf berita acara hanya opsional.
- **KF-16 Profil portal DPMD.** Struktur isian portal belum ada, jadi DPMD menyusun profil isian sendiri (bidang, sub bidang, kategori, judul kolom, satuan) dari Daftar Data 2027, untuk diusulkan ke Walidata.

### P3: kemudahan kerja

- **KF-17 Input manual** per dataset-periode (tabel desa × variabel) lewat jalur audit yang sama dengan impor.
- **KF-18 Halaman Audit** yang bisa disaring dan dicetak sebagai lampiran EPSS.
- **KF-19 Ringkasan siklus** di Beranda: jumlah dataset per status untuk periode berjalan.

## 6. Kebutuhan metadata dan keluaran

Isian dirangkum dari Peraturan BPS 5/2020 dan perlu dicocokkan dengan formulir aplikasi metadata BPS
sebelum skema ditetapkan. Rincian: `docs/spec/metadata.md` dan `docs/spec/paket-serah-data.md`.

| Jenis  | Isian wajib (miring = sudah ada di Tabularium)                                                                                                                                                   |
| ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| MS-Keg | Judul, tahun, jenis kegiatan, penyelenggara, penanggung jawab, tujuan, cakupan wilayah, frekuensi, jadwal, metode dan sarana pengumpulan, unit observasi, daftar variabel                        |
| MS-Var | _Nama_, alias, _konsep_, _definisi_, referensi pemilihan, referensi waktu, _tipe data_, klasifikasi isian, aturan validasi, kalimat pertanyaan, akses umum                                       |
| MS-Ind | _Nama_, konsep, _definisi_, _interpretasi_, _rumus_, ukuran, _satuan_, klasifikasi penyajian, komposit, indikator pembangun, _variabel pembangun_, level estimasi, kumulatif, kegiatan penghasil |

| Keluaran per dataset-periode                            | Format                | Dasar                                                        |
| ------------------------------------------------------- | --------------------- | ------------------------------------------------------------ |
| Tabel data per desa dengan kode wilayah Kemendagri      | CSV (UTF-8), XLSX     | Prinsip SDI: standar data, interoperabilitas, kode referensi |
| Isian portal Satu Data Karangasem                       | Lembar Input SDI, CSV | Perbup 12/2022                                               |
| Lembar metadata                                         | XLSX, JSON            | Peraturan BPS 5/2020                                         |
| Laporan hasil pemeriksaan                               | PDF                   | Bukti pemeriksaan; EPSS                                      |
| Draf berita acara serah data (opsional, arsip internal) | DOCX/PDF              | Tidak wajib: serah data dilakukan lewat input portal         |
| Ringkasan paket dan hash                                | JSON                  | Integritas paket                                             |

## 7. Kebutuhan non-fungsional

- Jejak tidak terputus: perpindahan status, persetujuan, revisi, dan pembuatan paket masuk audit tambah-saja.
- Lokal dan luring; tidak ada unggah otomatis.
- Nilai kosong bukan nol, juga di ekspor (kode status nilai dijelaskan di lembar metadata).
- Reprodusibel: paket dari versi yang sama menghasilkan isi data dan hash yang sama.
- Antarmuka, laporan, dan berita acara berbahasa Indonesia; pesan galat menyebut langkah perbaikan.
- Migrasi aman dan teruji; status lama dipindahkan tanpa kehilangan riwayat.
- Tanpa data nyata di repo.
- Siap multi-pengguna: pelaku di audit dan persetujuan menyimpan nama dan peran.

## 8. Kriteria penerimaan

| Kebutuhan    | Kriteria                                                                                                                                                                                                                                 |
| ------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| KF-01, KF-02 | Dataset yang sama bisa disetujui untuk 2025 dan draf untuk 2026. Draf langsung ke disetujui ditolak dengan pesan yang menyebut langkah terlewat.                                                                                         |
| KF-02        | Perpindahan tanpa alasan ditolak; setiap perpindahan berhasil muncul satu baris di audit.                                                                                                                                                |
| KF-03        | Perpindahan ke disetujui tanpa nama peninjau atau tanggal ditolak.                                                                                                                                                                       |
| KF-04        | Mengubah nilai periode berstatus diserahkan ditolak. Setelah "buka revisi", status draf, versi naik satu, nilai versi lama masih bisa dilihat.                                                                                           |
| KF-05        | Paket serah data tidak bisa dibuat untuk draf/diperiksa; ekspor draf internal bertanda "DRAF, BELUM DIPERIKSA".                                                                                                                          |
| KF-08        | Data uji kecamatan dengan 7 dari 8 desa memunculkan galat cakupan; persentase 105 dan pembilang > penyebut memunculkan galat.                                                                                                            |
| KF-09, KF-10 | Validasi bisa dijalankan ulang dari halaman Kualitas Data; peringatan tanpa catatan menghalangi perpindahan ke diperiksa.                                                                                                                |
| KF-11, KF-12 | Nama indikator tanpa ukuran di depan memunculkan peringatan; indikator tanpa ukuran atau level estimasi tidak bisa masuk diperiksa.                                                                                                      |
| KF-15        | Paket berisi tabel data (CSV, XLSX), lembar metadata, laporan pemeriksaan, dan ringkasan hash; CSV memuat kode wilayah desa Kemendagri untuk 78 desa dan kelurahan; dua kali pembuatan dari versi yang sama menghasilkan hash data sama. |
| KF-16        | Profil isian DPMD mencakup seluruh indikator Daftar Data 2027 dan lolos pemeriksaan kaidah nama BPS.                                                                                                                                     |
| KF-17        | Nilai input manual tercatat di audit dengan sumber "manual" dan bisa dibatalkan per batch.                                                                                                                                               |

## 9. Fase rilis dan status penerapan

Keadaan 26 Desember 2026, versi 0.1.0.

| Kebutuhan     | Status   | Catatan                                                                                              |
| ------------- | -------- | ---------------------------------------------------------------------------------------------------- |
| KF-01 - KF-03 | Selesai  | `status-dataset-periode.md`                                                                          |
| KF-04         | Sebagian | Kunci, revisi, dan nomor versi ada. Salinan penuh nilai per versi yang diserahkan belum.             |
| KF-05         | Sebagian | Paket dan publikasi ditahan sampai disetujui. Lembar Input SDI belum ditahan atau diberi tanda draf. |
| KF-06         | Selesai  | Registri terpisah tidak ada lagi di layar; serah data dicatat lewat status periode.                  |
| KF-07 - KF-10 | Selesai  | `validasi-silang.md`                                                                                 |
| KF-11 - KF-14 | Selesai  | `metadata.md`. Format nasional dari PP pelaksana UU 28/2026 belum terbit.                            |
| KF-15         | Selesai  | `paket-serah-data.md`                                                                                |
| KF-16         | Belum    | Menunggu Daftar Data 2027 final.                                                                     |
| KF-17         | Sebagian | Isi langsung tersimpan dengan audit (`dataset-umum.md`); pembatalan per batch belum.                 |
| KF-18         | Selesai  | `riwayat-perubahan.md`                                                                               |
| KF-19         | Sebagian | Beranda memuat daftar Perlu dikerjakan; hitungan dataset per status belum.                           |

Di luar rencana awal, aplikasi juga sudah punya dataset untuk segala jenis data, daftar rincian, perlindungan data
pribadi, indikator lintas dataset, impor isian formulir, arsip, dan pemasang CachyOS/Arch serta Windows. Lihat `docs/spec/README.md`.

Urutan fase semula:

1. **Fase 0, spesifikasi.** PRD ini, `docs/spec/`, ADR status dan versi, `docs/normative/`.
2. **Fase 1, pemeriksaan sah (P1).** KF-01 sampai KF-10.
3. **Fase 2, metadata dan paket (P2).** KF-11 sampai KF-16.
4. **Fase 3, kemudahan kerja (P3).** KF-17 sampai KF-19.

Perbaikan bug antarmuka dan fondasi tampilan (tanpa perubahan skema) berjalan bersamaan dengan Fase 0.
Lihat `docs/spec/navigasi-dan-tampilan.md`.

## 10. Keputusan dan pertanyaan terbuka

**Sudah diputuskan pengguna (17 Desember 2026)**

1. Peninjau dan penyetuju sebelum serah data adalah Sekretaris DPMD sebagai Walidata Pendukung, sesuai Kepbup 484/HK/2022.
2. Serah data ke Walidata dilakukan dengan input langsung ke portal Satu Data. Status `diserahkan` berarti data sudah diinput ke portal; buktinya tangkapan layar atau nomor laporan portal.
3. Struktur isian portal untuk data DPMD belum ada. DPMD menyusun profil isian sendiri yang memuat data penting dan perlu, dari Daftar Data 2027.

**Masih terbuka**

1. Aplikasi dan format metadata BPS Kabupaten Karangasem untuk MS-Keg, MS-Ind, MS-Var.
2. Satu MS-Keg untuk seluruh kompilasi DPMD per tahun, atau satu per bidang?
3. Format metadata nasional dari PP pelaksana UU 28/2026 (paling lambat 3 November 2027), bila berbeda dari MS-Keg/Ind/Var BPS. Kewajiban Produsen Data menurut UU 28/2026 sudah dikaji 17 Desember 2026; usulan penyesuaian PRD menunggu keputusan pengguna.
4. Nomor UU Statistik yang baru setelah diundangkan.
