// SPDX-License-Identifier: AGPL-3.0-only
// Logika tampilan Kualitas Data dan perbaikan data (docs/spec/validasi-silang.md, perbaikan-data.md).
// Aturan validasi dan penyimpanan dijaga di Rust; berkas ini hanya mengolah isian dan tampilan.
import type { ItemPerbaikan, SelTersimpan, StatusNilai, Temuan } from './api.ts';
import { LABEL } from './labels.ts';
import { formatAngka } from './format.ts';

export function tautanKualitas(datasetId: number, periode: string): string {
	return `/kualitas?dataset=${datasetId}&periode=${encodeURIComponent(periode)}`;
}

export interface KelompokTemuan {
	rule_id: number;
	judul: string;
	severity: 'warning' | 'fail';
	temuan: Temuan[];
	tanpaCatatan: number;
}

/** Temuan per aturan dan tingkat, dengan urutan kemunculan dipertahankan (galat dulu). */
export function kelompokkan(temuan: Temuan[]): KelompokTemuan[] {
	const peta = new Map<string, KelompokTemuan>();
	for (const t of temuan) {
		const kunci = `${t.rule_id}|${t.severity}`;
		let k = peta.get(kunci);
		if (!k) {
			k = {
				rule_id: t.rule_id,
				judul: t.judul_aturan,
				severity: t.severity,
				temuan: [],
				tanpaCatatan: 0
			};
			peta.set(kunci, k);
		}
		k.temuan.push(t);
		if (t.severity === 'warning' && !t.note) k.tanpaCatatan++;
	}
	return [...peta.values()];
}

export type NilaiIsian = Pick<ItemPerbaikan, 'value_status' | 'value_num' | 'value_text'>;

/**
 * Angka gaya Indonesia: titik pemisah ribuan, koma desimal. "79.63" (bukan kelompok tiga angka)
 * tetap dibaca 79,63 karena sering disalin dari Excel. Null bila bukan angka, termasuk yang berisi
 * spasi atau tab: "32 8 9" adalah beberapa sel, bukan 3289.
 */
export function bacaAngka(teks: string): number | null {
	let t = teks.trim();
	if (/^-?[1-9]\d{0,2}(\.\d{3})+(,\d+)?$/.test(t)) t = t.replace(/\./g, '').replace(',', '.');
	else if (/^-?\d+,\d+$/.test(t)) t = t.replace(',', '.');
	return /^-?\d+(\.\d+)?$/.test(t) ? Number(t) : null;
}

const numerik = (tipe: string) => tipe === 'integer' || tipe === 'decimal';

/** Isi sel menjadi nilai. Sel yang dikosongkan berarti `kosong`, tidak pernah nol. */
export function bacaIsian(teks: string, tipe: string): NilaiIsian | { galat: string } {
	const t = teks.trim();
	const tanpa = (value_status: StatusNilai) => ({
		value_status,
		value_num: null,
		value_text: null
	});
	if (t === '') return tanpa('kosong');
	for (const [kode, nama] of Object.entries(LABEL.status_nilai)) {
		if (kode !== 'terisi' && t.toLowerCase() === nama.toLowerCase())
			return tanpa(kode as StatusNilai);
	}
	if (tipe === 'date') {
		const d = /^\d{4}-\d{2}-\d{2}$/.test(t) ? new Date(`${t}T00:00:00Z`) : null;
		if (!d || Number.isNaN(d.getTime()) || d.toISOString().slice(0, 10) !== t)
			return { galat: 'Tulis TTTT-BB-HH, misalnya 2026-12-21' };
	}
	if (!numerik(tipe)) return { value_status: 'terisi', value_num: null, value_text: t };
	const n = bacaAngka(t);
	if (n === null) return { galat: 'Bukan angka' };
	if (tipe === 'integer' && !Number.isInteger(n)) return { galat: 'Harus bilangan bulat' };
	return { value_status: 'terisi', value_num: n, value_text: null };
}

/** Teks awal sel isian. Status selain terisi ditulis dengan kata-katanya; kosong = sel kosong. */
export function teksSel(sel: SelTersimpan | undefined): string {
	if (!sel || sel.status === 'kosong') return '';
	if (sel.status !== 'terisi') return LABEL.status_nilai[sel.status];
	return typeof sel.nilai === 'number' ? String(sel.nilai).replace('.', ',') : (sel.nilai ?? '');
}

/** True bila isian berbeda dari yang tersimpan. Sel yang belum ada nilainya = belum berubah bila kosong. */
export function berubah(sel: SelTersimpan | undefined, baru: NilaiIsian): boolean {
	if (!sel) return baru.value_status !== 'kosong';
	if (sel.status !== baru.value_status) return true;
	return sel.status === 'terisi' && sel.nilai !== (baru.value_num ?? baru.value_text);
}

/** Nilai siap baca untuk daftar perubahan dan riwayat. */
export function tampilNilai(
	status: string | null | undefined,
	nilai: string | number | null | undefined
): string {
	if (!status) return 'belum ada';
	if (status !== 'terisi') return LABEL.status_nilai[status as StatusNilai] ?? status;
	if (typeof nilai === 'string' && /^-?\d+(\.\d+)?$/.test(nilai)) return formatAngka(Number(nilai));
	return formatAngka(nilai);
}

/** Satu baris di dialog konfirmasi perbaikan. */
export interface Perubahan {
	unit_name: string;
	variable_name: string;
	lama: string;
	item: ItemPerbaikan;
}

/** Akibat perbaikan terhadap status, ditampilkan sebelum disimpan. Null bila masih draf. */
export function akibatPerbaikan(status: string): string | null {
	switch (status) {
		case 'diperiksa':
		case 'disetujui':
			return 'Status data ini akan kembali ke Draf, jadi perlu diperiksa dan disetujui lagi.';
		case 'diserahkan':
		case 'diterima':
			return 'Data ini sudah diserahkan ke Walidata. Menyimpan perbaikan akan membuka revisi: versi naik satu, status kembali ke Draf, dan data perlu diserahkan ulang.';
		default:
			return null;
	}
}
