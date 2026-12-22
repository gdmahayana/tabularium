// SPDX-License-Identifier: AGPL-3.0-only
// Bantuan wizard impor: tebakan pemetaan kolom dan pembagian baris menurut periode.
import { periksaPeriode } from './periode.ts';

export type BarisBerkas = Record<string, unknown>;

/** Sama dengan pembersihan nama kolom di sidecar: huruf kecil, spasi menjadi garis bawah. */
const rapat = (t: string) =>
	t
		.trim()
		.toLowerCase()
		.replace(/\s+/g, '_')
		.replace(/[^a-z0-9_]/g, '');

/** Kolom yang kode atau namanya persis sama dengan variabel dipetakan; sisanya dipilih operator. */
export function petakanOtomatis(
	kolom: string[],
	variabel: { id: number; code: string; name: string }[]
): Record<string, number> {
	const hasil: Record<string, number> = {};
	const terpakai = new Set<number>();
	for (const k of kolom) {
		const v = variabel.find(
			(v) => !terpakai.has(v.id) && (rapat(v.code) === rapat(k) || rapat(v.name) === rapat(k))
		);
		if (!v) continue;
		hasil[k] = v.id;
		terpakai.add(v.id);
	}
	return hasil;
}

/** Baris satu periode; `nomor` adalah nomor barisnya di berkas (mulai 1). */
export type BagianPeriode = { periode: string; baris: BarisBerkas[]; nomor: number[] };

const teksSel = (v: unknown) => (v === null || v === undefined ? '' : String(v).trim());

/**
 * Bagi baris menurut kolom periode. Baris tanpa periode atau dengan periode yang salah tulis
 * dikembalikan sebagai galat, tidak dibuang diam-diam.
 */
export function bagiPeriode(
	baris: BarisBerkas[],
	kolom: string,
	tipe: string
): { bagian: BagianPeriode[]; galat: string | null } {
	const peta = new Map<string, BagianPeriode>();
	for (const [i, b] of baris.entries()) {
		const p = teksSel(b[kolom]);
		const salah = periksaPeriode(tipe, p);
		if (salah) return { bagian: [], galat: `Baris ${i + 1}: ${salah}` };
		const isi = peta.get(p);
		if (isi) {
			isi.baris.push(b);
			isi.nomor.push(i + 1);
		} else peta.set(p, { periode: p, baris: [b], nomor: [i + 1] });
	}
	const bagian = [...peta.values()].sort((a, b) => a.periode.localeCompare(b.periode));
	return { bagian, galat: null };
}

/** Nama acuan di satu baris berkas; kosong bila dataset tanpa acuan. */
export const namaBaris = (b: BarisBerkas, kolom: string): string =>
	kolom ? teksSel(b[kolom]) : '';

/** Pesan validasi menghitung baris per periode; ganti dengan nomor baris di berkas. */
export const nomorBerkas = (pesan: string, nomor: number[]): string =>
	pesan.replace(/^Baris (\d+)/, (utuh, n) => (nomor[n - 1] ? `Baris ${nomor[n - 1]}` : utuh));
