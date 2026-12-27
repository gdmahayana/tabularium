# Tabularium

Aplikasi desktop untuk mengelola, memeriksa, dan menyerahkan data statistik sektoral. Tabularium membantu
instansi pemerintah mengikuti siklus Satu Data: data direncanakan, dikumpulkan, diperiksa, disetujui, lalu
diserahkan ke Walidata bersama metadatanya.

Datanya disimpan di komputer sendiri. Tidak ada akun, layanan cloud, atau unggahan otomatis.

> **Status:** versi 0.1.0, masih dikembangkan. Aplikasi dirancang bersama Dinas Pemberdayaan Masyarakat dan Desa
> (DPMD) Kabupaten Karangasem, tetapi jenis data dan daerahnya tidak dibatasi. Buat cadangan sebelum memperbarui.

## Yang bisa dilakukan

**Perencanaan**

- Membuat dataset per wilayah, per baris daftar sendiri (misalnya OPD atau sekolah), satu angka keseluruhan, atau
  daftar rincian seperti aset per barang dan pegawai per orang.
- Mengambil daftar kecamatan, desa, dan kelurahan dari rujukan kode wilayah Kemendagri untuk 514 kabupaten/kota.
- Mengisi metadata kegiatan, variabel, dan indikator (MS-Keg, MS-Var, MS-Ind) menurut Peraturan BPS 5/2020.
- Menyusun indikator dari satu atau beberapa dataset: persentase, jumlah, rata-rata, atau rumus sendiri.

**Pengumpulan**

- Mengunduh templat Excel, mengimpor Excel atau CSV, atau mengisi langsung di aplikasi.
- Mengimpor susunan dataset, variabel, indikator, dan isian formulir lain dari satu berkas Excel.

**Pemeriksaan**

- Memeriksa cakupan, isian kosong, batas nilai, perubahan ekstrem, dan kecocokan antardata.
- Memperbaiki nilai dengan alasan; nilai lamanya tetap tersimpan.
- Mencatat status tiap dataset per periode: Draf, Diperiksa, Disetujui, Diserahkan, Diterima.

**Penyebarluasan**

- Menampilkan dasbor per dataset dan mengekspornya ke PDF, PNG, CSV, HTML, dan Excel.
- Membuat paket serah data: tabel data, metadata, laporan pemeriksaan, dan hash tiap berkas.
- Menyusun Lembar Input SDI untuk diketik ke portal Satu Data.

Riwayat perubahan bisa disaring dan disimpan sebagai PDF. Database bisa dicadangkan dan dipulihkan dari aplikasi.

## Batas saat ini

- Satu pengguna per komputer; belum ada login atau hak akses.
- Database dan cadangan belum dienkripsi. Bila memuat data pribadi, aktifkan enkripsi disk.
- Pemasang baru tersedia untuk CachyOS dan Arch Linux. Windows belum diuji.
- Lembar Input SDI menjumlahkan data satu kabupaten/kota, dan contoh pemetaannya masih data PKK.
- Pengiriman ke portal Satu Data dilakukan sendiri oleh operator.

## Memasang di CachyOS atau Arch Linux

Paket jadi belum diterbitkan di GitHub, jadi paketnya dibuat dari kode sumber:

```sh
sudo pacman -S --needed base-devel git webkit2gtk-4.1 nodejs npm rust uv
git clone https://github.com/gdmahayana/tabularium.git
cd tabularium
npm ci
npm run bundle
sudo pacman -U src-tauri/target/release/bundle/pacman/tabularium-*.pkg.tar.zst
```

Setelah terpasang, buka Tabularium dari menu aplikasi. Untuk memperbarui, jalankan `git pull` lalu ulangi mulai
`npm ci`. Data ada di `~/.local/share/io.github.gdmahayana.tabularium` dan tidak dihapus saat aplikasi diperbarui
atau dicopot. Rinciannya di [docs/spec/pemasang.md](docs/spec/pemasang.md).

## Mulai memakai

1. Buka **Katalog** dan ambil daftar wilayah. Lewati langkah ini bila datanya tidak per wilayah.
2. Buat dataset beserta variabelnya, atau impor susunannya dari Excel.
3. Buka **Templat dan impor**, unduh templat, isi, lalu impor.
4. Selesaikan temuan di **Kualitas Data** dan lengkapi metadata.
5. Catat persetujuan di **Persetujuan**, lalu buat **Paket serah data**.

Beranda menampilkan langkah yang belum selesai untuk dataset yang sedang dibuka. Untuk mencoba tanpa data asli, pakai
berkas di [examples/](examples/README.md).

## Pengembangan

Dibutuhkan Node.js 22.17 atau lebih baru, Rust, [uv](https://docs.astral.sh/uv/), dan pustaka sistem
[Tauri 2](https://v2.tauri.app/start/prerequisites/). uv menyiapkan Python 3.14 bila belum ada.

```sh
npm ci

# Pembaca Excel dicari di sebelah program hasil kompilasi
mkdir -p src-tauri/target/debug
printf '#!/bin/sh\nexec uv run --project "%s/sidecar" python "%s/sidecar/entry.py"\n' "$PWD" "$PWD" \
  > src-tauri/target/debug/tabularium-sidecar
chmod +x src-tauri/target/debug/tabularium-sidecar

npx tauri dev
```

Mode pengembangan memakai folder data yang sama dengan aplikasi terpasang. Jangan membuka keduanya bersamaan, dan
cadangkan data asli lebih dulu.

Pemeriksaan sebelum mengirim perubahan:

```sh
npm run check
npm test
cargo test --manifest-path src-tauri/Cargo.toml
(cd sidecar && uv run pytest)
```

| Bagian       | Teknologi                | Tugas                                                   |
| ------------ | ------------------------ | ------------------------------------------------------- |
| `src/`       | SvelteKit, TypeScript    | Tampilan; hanya memanggil perintah Tauri                |
| `src-tauri/` | Rust, Tauri, SQLite      | Aturan data, rumus, audit, dan semua penulisan database |
| `sidecar/`   | Python, openpyxl, pandas | Membaca dan menulis berkas Excel                        |
| `docs/`      | Markdown                 | Kebutuhan produk, spesifikasi, dan keputusan teknis     |

## Dokumentasi

- [Kebutuhan produk](docs/PRD.md), termasuk bagian yang sudah dan belum diterapkan
- [Spesifikasi per modul](docs/spec/README.md)
- [Keputusan teknis](docs/adr/)
- [Rujukan peraturan](docs/normative/README.md)

## Ikut berkontribusi

Laporkan masalah atau usulan di [Issues](https://github.com/gdmahayana/tabularium/issues). Sebelum mengubah kode, baca
[AGENTS.md](AGENTS.md); aturannya berlaku juga untuk pengembang. Jangan menyertakan data asli di kode, tes, tangkapan
layar, atau laporan masalah.

## Lisensi

[AGPL-3.0](LICENSE). Rujukan kode wilayah berasal dari [cahyadsn/wilayah](https://github.com/cahyadsn/wilayah)
berlisensi MIT; lihat [src-tauri/data/README.md](src-tauri/data/README.md).
