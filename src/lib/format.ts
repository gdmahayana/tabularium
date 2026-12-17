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

/** Tanggal dan jam dari string ISO 8601; string yang tidak bisa dibaca dikembalikan apa adanya. */
export function formatWaktu(iso: string | null | undefined): string {
	if (!iso) return '—';
	const t = new Date(iso);
	return Number.isNaN(t.getTime()) ? iso : waktu.format(t);
}
