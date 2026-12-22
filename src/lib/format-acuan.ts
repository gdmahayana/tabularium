// SPDX-License-Identifier: AGPL-3.0-only
// Pembantu tampilan daftar acuan (docs/spec/daftar-acuan.md). Aturan perubahannya ada di Rust.
import type { BarisKelola, BedaAcuan, DaftarAcuan } from './api.ts';

/** Kode Kemendagri bertitik: 9901012001 menjadi 99.01.01.2001. Kode lain apa adanya. */
export function tampilKode(kode: string | null, wilayah: boolean): string {
	if (!kode || !wilayah || !/^\d{4,10}$/.test(kode)) return kode ?? '';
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

export const JUDUL_BEDA: Record<BedaAcuan['jenis'], string> = {
	ubah: 'Berubah',
	baru: 'Baru',
	aktif: 'Berlaku lagi',
	hilang: 'Tidak ada di daftar pembanding'
};

/** Yang hilang tidak dicentang dari awal: berkas yang tidak lengkap tidak boleh menonaktifkan baris. */
export function pilihanAwal(beda: BedaAcuan[]): string[] {
	return beda.filter((b) => b.jenis !== 'hilang').map((b) => b.kunci);
}

/** Satu perbedaan dalam satu kalimat pendek: hanya bagian yang berubah yang disebut. */
export function keteranganBeda(b: BedaAcuan, wilayah: boolean): string {
	const kode = tampilKode(b.kode, wilayah);
	if (b.jenis !== 'ubah') {
		const hubungan = b.jenis === 'baru' && b.hubungan ? `, terhubung ke ${b.hubungan}` : '';
		return `${b.nama}${kode ? ` (${kode})` : ''}${hubungan}`;
	}
	const bagian = [];
	if (b.nama !== b.nama_lama) bagian.push(`nama menjadi ${b.nama}`);
	if (b.kode !== b.kode_lama)
		bagian.push(
			b.kode_lama ? `kode ${tampilKode(b.kode_lama, wilayah)} menjadi ${kode}` : `kode ${kode}`
		);
	if (b.hubungan !== b.hubungan_lama) bagian.push(`terhubung ke ${b.hubungan ?? 'tidak ada'}`);
	return `${b.nama_lama}: ${bagian.join(', ')}`;
}

/** Saring menurut nama atau kode; kecamatan ikut tampil bila ada desanya yang cocok. */
export function saringBaris(
	isi: BarisKelola[],
	cari: string,
	tampilkanNonaktif: boolean,
	hanyaBelumTerhubung = false
): BarisKelola[] {
	const c = cari.trim().toLowerCase();
	const kode = c.replaceAll('.', '');
	const cocok = (w: BarisKelola) =>
		!c ||
		w.nama.toLowerCase().includes(c) ||
		(w.hubungan?.toLowerCase().includes(c) ?? false) ||
		(w.kode?.toLowerCase().startsWith(kode) ?? false);
	const dasar = isi.filter(
		(w) =>
			(tampilkanNonaktif || !w.valid_to) &&
			(!hanyaBelumTerhubung || (!w.hubungan_id && !w.valid_to))
	);
	const berisi = new Set(
		dasar.filter((w) => w.jenis !== 'kecamatan' && cocok(w)).map((w) => w.kecamatan)
	);
	return dasar.filter((w) => cocok(w) || (w.jenis === 'kecamatan' && berisi.has(w.kecamatan)));
}

/** Pilihan tujuan hubungan untuk daftar `list`: tingkat wilayah, atau daftar umum yang tidak berantai. */
export function pilihanTujuan(
	semua: DaftarAcuan[],
	list: number
): { nilai: string; label: string }[] {
	if (semua.some((d) => d.link_list_id === list)) return [];
	const wilayah = semua.filter((d) => d.kind === 'wilayah' && d.jumlah > 0);
	const nama = (d: DaftarAcuan) => (wilayah.length > 1 ? `, ${d.name}` : '');
	return [
		...wilayah.flatMap((d) => [
			{ nilai: `${d.id}:kecamatan`, label: `Kecamatan${nama(d)}` },
			{ nilai: `${d.id}:desa`, label: `Desa atau kelurahan${nama(d)}` }
		]),
		...semua
			.filter((d) => d.kind === 'umum' && d.id !== list && d.link_list_id === null)
			.map((d) => ({ nilai: `${d.id}:item`, label: d.name }))
	];
}

/** Daftar yang tampil di Katalog: buatan sendiri, dan wilayah yang sudah berisi. */
export const acuanBerisi = (semua: DaftarAcuan[]): DaftarAcuan[] =>
	semua.filter((d) => d.kind === 'umum' || (d.kind === 'wilayah' && d.kecamatan > 0));

/** "8 kecamatan, 78 desa atau kelurahan, dipakai 2 dataset". */
export function ringkasAcuan(d: DaftarAcuan): string {
	const isi =
		d.kind === 'wilayah'
			? `${d.kecamatan} kecamatan, ${d.jumlah} desa atau kelurahan`
			: `${d.jumlah} baris`;
	return `${isi}, ${d.dataset ? `dipakai ${d.dataset} dataset` : 'belum dipakai dataset'}`;
}
