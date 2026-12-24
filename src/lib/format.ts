// SPDX-License-Identifier: AGPL-3.0-only
// Format angka dan tanggal gaya Indonesia (1.234,5; 17 Des 2026 11.26).

const angka = new Intl.NumberFormat('id-ID', { maximumFractionDigits: 2 });
const waktu = new Intl.DateTimeFormat('id-ID', { dateStyle: 'medium', timeStyle: 'short' });

/** Angka dengan pemisah ribuan titik dan desimal koma; selain angka dikembalikan apa adanya. */
export function formatAngka(nilai: unknown): string {
	if (typeof nilai === 'number' && Number.isFinite(nilai)) return angka.format(nilai);
	if (nilai === null || nilai === undefined) return '—';
	return String(nilai);
}

/** Tanggal hari ini menurut jam komputer, TTTT-BB-HH. `toISOString` memakai UTC, jadi di Bali masih
 * kemarin sampai pukul 08.00. */
export function hariIni(kini = new Date()): string {
	const dua = (n: number) => String(n).padStart(2, '0');
	return `${kini.getFullYear()}-${dua(kini.getMonth() + 1)}-${dua(kini.getDate())}`;
}

/** Nama berkas dari jalur lengkap, baik gaya Linux maupun Windows. */
export const namaDariJalur = (jalur: string) => jalur.split(/[\\/]/).pop() ?? jalur;

/** Judul cadangan dari nama berkasnya, yang memuat waktu UTC (tabularium_20260102_030405.sqlite). */
export function judulCadangan(jalur: string): string {
	const nama = namaDariJalur(jalur);
	const m = nama.match(/(\d{4})(\d\d)(\d\d)_(\d\d)(\d\d)(\d\d)\.sqlite$/);
	if (!m) return nama;
	const saat = formatWaktu(`${m[1]}-${m[2]}-${m[3]}T${m[4]}:${m[5]}:${m[6]}Z`);
	return nama.startsWith('sebelum_restore_') ? `${saat}, dibuat otomatis sebelum pemulihan` : saat;
}

/** Tanggal dan jam dari string ISO 8601; string yang tidak bisa dibaca dikembalikan apa adanya. */
export function formatWaktu(iso: string | null | undefined): string {
	if (!iso) return '—';
	const t = new Date(iso);
	return Number.isNaN(t.getTime()) ? iso : waktu.format(t);
}
