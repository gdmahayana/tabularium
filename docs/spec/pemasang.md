# Spesifikasi: pemasang aplikasi

- **Status:** Diterapkan untuk CachyOS/Arch (`packaging/arch/`). Windows belum dibuat.

## Membuat dan memasang

```sh
sudo pacman -S --needed base-devel webkit2gtk-4.1 nodejs npm rust uv
npm ci
npm run bundle
sudo pacman -U src-tauri/target/release/bundle/pacman/tabularium-*.pkg.tar.zst
```

Pembaruan memakai perintah `pacman -U` yang sama dengan paket baru. Mencopot: `sudo pacman -R tabularium`.
Nomor versi diambil dari `src-tauri/tauri.conf.json`; naikkan di sana (dan di `Cargo.toml`) sebelum membuat paket baru.

## Data pengguna

Paket hanya berisi berkas di `/usr`. Database dan cadangan ada di
`~/.local/share/io.github.gdmahayana.tabularium` dan tidak disentuh saat memasang, memperbarui, atau mencopot.
Aplikasi terpasang dan `npx tauri dev` memakai folder yang sama, jadi datanya juga sama. Jangan membuka keduanya
bersamaan.

Saat versi baru membawa migrasi, database dicadangkan otomatis sebelum diubah. Bila database tidak bisa dibuka
(misalnya dibuat versi yang lebih baru), aplikasi menampilkan alasannya lalu menutup tanpa mengubah data.

## Isi paket

- `/usr/bin/tabularium`: aplikasi, dengan halaman statis dari `adapter-static` (satu `index.html` untuk semua rute).
- `/usr/lib/Tabularium/sidecar/`: pembaca Excel hasil PyInstaller, sudah memuat Python, jadi tidak bergantung pada
  Python di komputer. Saat pengembangan, aplikasi memakai `tabularium-sidecar` di sebelah programnya.

## Dependency pembuat paket

Keduanya hanya dipakai saat membangun:

- `@sveltejs/adapter-static` (MIT), menggantikan `adapter-auto` yang tidak menghasilkan berkas untuk Tauri.
- `pyinstaller` (GPL-2.0 dengan pengecualian untuk program yang dibundel), supaya pengguna tidak perlu memasang Python.
