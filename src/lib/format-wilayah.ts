// SPDX-License-Identifier: AGPL-3.0-only
// Pembantu tampilan wilayah (docs/spec/wilayah.md). Aturan perubahan wilayah ada di Rust.

import type { BedaWilayah, Wilayah } from './api';

/** Kode Kemendagri bertitik: 5107012001 menjadi 51.07.01.2001. */
export function kodeBertitik(kode: string | null): string {
	if (!kode) return '';
	return [kode.slice(0, 2), kode.slice(2, 4), kode.slice(4, 6), kode.slice(6)]
		.filter(Boolean)
		.join('.');
}

/** "8 kecamatan, 75 desa, 3 kelurahan"; jenis yang tidak ada tidak disebut. */
export function ringkasIsi(p: { kecamatan: number; desa: number; kelurahan: number }): string {
	const n = new Intl.NumberFormat('id-ID');
	return (['kecamatan', 'desa', 'kelurahan'] as const)
		.filter((k) => p[k] > 0)
		.map((k) => `${n.format(p[k])} ${k}`)
		.join(', ');
}

export const JUDUL_BEDA: Record<BedaWilayah['jenis'], string> = {
	baru: 'Wilayah baru',
	aktif: 'Berlaku lagi',
	nama: 'Ganti nama',
	kode: 'Ganti kode',
	hilang: 'Tidak ada di daftar pembanding'
};

/** Yang hilang tidak dicentang dari awal: berkas yang tidak lengkap tidak boleh menonaktifkan desa. */
export function pilihanAwal(beda: BedaWilayah[]): string[] {
	return beda.filter((b) => b.jenis !== 'hilang').map((b) => b.kunci);
}

export function keteranganBeda(b: BedaWilayah): string {
	switch (b.jenis) {
		case 'nama':
			return `${b.nama_lama} menjadi ${b.nama}`;
		case 'kode':
			return `${b.nama}: ${kodeBertitik(b.kode_lama)} menjadi ${kodeBertitik(b.kode)}`;
		default:
			return `${b.nama} (${kodeBertitik(b.kode)})`;
	}
}

/** Saring menurut nama atau kode; kecamatan ikut tampil bila ada desanya yang cocok. */
export function saringWilayah(
	daftar: Wilayah[],
	cari: string,
	kecamatan: string,
	tampilkanNonaktif: boolean
): Wilayah[] {
	const c = cari.trim().toLowerCase();
	const kode = c.replaceAll('.', '');
	const cocok = (w: Wilayah) =>
		!c || w.nama.toLowerCase().includes(c) || (/^\d+$/.test(kode) && !!w.kode?.startsWith(kode));
	const dasar = daftar.filter(
		(w) => (tampilkanNonaktif || !w.valid_to) && (!kecamatan || w.kecamatan === kecamatan)
	);
	const berisi = new Set(
		dasar.filter((w) => w.jenis !== 'kecamatan' && cocok(w)).map((w) => w.kecamatan)
	);
	return dasar.filter((w) => cocok(w) || (w.jenis === 'kecamatan' && berisi.has(w.kecamatan)));
}
