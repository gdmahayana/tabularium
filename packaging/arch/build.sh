#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Membuat paket pacman untuk CachyOS/Arch. Jalankan sebagai pengguna biasa: npm run bundle
# Argumen tambahan diteruskan ke makepkg.
set -eu
cd "$(dirname "$0")/../.."
root=$PWD
bundle=$root/src-tauri/target/release/bundle

# Hasil lama dibuang supaya paket tidak memuat berkas versi sebelumnya.
rm -rf "$bundle/deb" "$bundle/pacman"
npx tauri build --config src-tauri/tauri.bundle.conf.json --bundles deb

mkdir -p "$bundle/pacman"
cd packaging/arch
TABULARIUM_ROOT=$root PKGDEST=$bundle/pacman BUILDDIR=$bundle/pacman-build \
	makepkg --force --cleanbuild --clean "$@"
ls "$bundle/pacman"
