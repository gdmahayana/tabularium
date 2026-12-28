# Spesifikasi: pemasang aplikasi

- **Status:** Diterapkan untuk CachyOS/Arch (`packaging/arch/`) dan Windows (`packaging/windows/`).

## CachyOS/Arch

```sh
sudo pacman -S --needed base-devel webkit2gtk-4.1 nodejs npm rust uv
npm ci
npm run bundle
sudo pacman -U src-tauri/target/release/bundle/pacman/tabularium-*.pkg.tar.zst
```

Pembaruan memakai perintah `pacman -U` yang sama dengan paket baru. Mencopot: `sudo pacman -R tabularium`.
Nomor versi diambil dari `src-tauri/tauri.conf.json`; naikkan di sana (dan di `Cargo.toml`) sebelum membuat paket baru.

Bila paket dibuat ulang tanpa mengganti versi, naikkan `pkgrel` di `packaging/arch/PKGBUILD`.

## Windows

```sh
npm ci
npm run bundle:windows
```

Harus dijalankan di Windows, karena PyInstaller tidak bisa membuat program Windows dari Linux. Hasilnya pemasang NSIS
di `src-tauri/target/release/bundle/nsis/`, dipasang per pengguna di `%LOCALAPPDATA%\Tabularium` tanpa hak
administrator. Pemasang belum ditandatangani, jadi SmartScreen menampilkan peringatan.

`packaging/windows/uji-pemasang.mjs` memasang, membuka, memperbarui, dan mencopot aplikasi. Jalankan hanya di mesin
uji, karena skrip itu menulis ke folder data aplikasi.

## Menerbitkan versi

Nomor versi berbentuk `0.FITUR.PERBAIKAN`:

- `PERBAIKAN` naik bila isinya hanya perbaikan, tanpa fitur baru dan tanpa migrasi database.
- `FITUR` naik, dan `PERBAIKAN` kembali ke 0, bila ada fitur baru atau migrasi. Versi lama menolak database yang sudah
  dimigrasi, jadi pengguna perlu tahu bahwa ia tidak bisa kembali ke versi sebelumnya tanpa memulihkan cadangan.
- `1.0.0` dipakai setelah satu siklus data asli selesai sampai diserahkan dan kebutuhan di `docs/PRD.md` bagian 9
  terpenuhi.

Alur `.github/workflows/rilis.yml` membuat dan menguji keduanya di GitHub Actions.

1. Naikkan versi di `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `Cargo.lock`, dan `src/routes/+layout.svelte`.
2. Tulis catatan rilis di `docs/rilis/<versi>.md`, lalu gabungkan ke `main`.
3. Terbitkan rilis dengan tag baru `v<versi>` dari `main` di halaman Releases GitHub. Setelah semua uji lulus
   (sekitar 10 menit), alur itu melampirkan kedua pemasang, `SHA256SUMS.txt`, dan catatan rilisnya.

## Data pengguna

Paket Arch hanya berisi berkas di `/usr`. Database dan cadangan ada di
`~/.local/share/io.github.gdmahayana.tabularium` dan tidak disentuh saat memasang, memperbarui, atau mencopot.
Aplikasi terpasang dan `npx tauri dev` memakai folder yang sama, jadi datanya juga sama. Jangan membuka keduanya
bersamaan.

Di Windows, datanya di `%APPDATA%\io.github.gdmahayana.tabularium` dan hanya dihapus bila pengguna mencentang
pilihan itu saat mencopot.

Saat versi baru membawa migrasi, database dicadangkan otomatis sebelum diubah. Bila database tidak bisa dibuka
(misalnya dibuat versi yang lebih baru), aplikasi menampilkan alasannya lalu menutup tanpa mengubah data.

## Isi paket Arch

- `/usr/bin/tabularium`: aplikasi, dengan halaman statis dari `adapter-static` (satu `index.html` untuk semua rute).
- `/usr/lib/Tabularium/sidecar/`: pembaca Excel hasil PyInstaller, sudah memuat Python, jadi tidak bergantung pada
  Python di komputer. Saat pengembangan, aplikasi memakai `tabularium-sidecar` di sebelah programnya.

## Dependency pembuat paket

Keduanya hanya dipakai saat membangun:

- `@sveltejs/adapter-static` (MIT), menggantikan `adapter-auto` yang tidak menghasilkan berkas untuk Tauri.
- `pyinstaller` (GPL-2.0 dengan pengecualian untuk program yang dibundel), supaya pengguna tidak perlu memasang Python.
