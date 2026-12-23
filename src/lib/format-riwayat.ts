// SPDX-License-Identifier: AGPL-3.0-only
// Pengelompokan dan tampilan riwayat perubahan (docs/spec/riwayat-perubahan.md).
import type { BarisRincian, Peristiwa, SaringanRiwayat } from './api.ts';
import { LABEL, label } from './labels.ts';
import { formatAngka } from './format.ts';

export const JENIS_PERUBAHAN: { nilai: SaringanRiwayat['jenis']; label: string }[] = [
	{ nilai: '', label: 'Semua perubahan' },
	{ nilai: 'data', label: 'Isi data' },
	{ nilai: 'status', label: 'Status dan paket' },
	{ nilai: 'struktur', label: 'Dataset, variabel, indikator, dan aturan' },
	{ nilai: 'acuan', label: 'Daftar acuan' }
];

const hari = new Intl.DateTimeFormat('id-ID', {
	weekday: 'long',
	day: 'numeric',
	month: 'long',
	year: 'numeric'
});
const jam = new Intl.DateTimeFormat('id-ID', { hour: '2-digit', minute: '2-digit' });

export const formatJam = (iso: string): string => jam.format(new Date(iso));

/** Peristiwa berurutan yang terjadi di hari setempat yang sama. */
export function perHari(daftar: Peristiwa[]): { hari: string; peristiwa: Peristiwa[] }[] {
	const hasil: { hari: string; peristiwa: Peristiwa[] }[] = [];
	for (const p of daftar) {
		const h = hari.format(new Date(p.waktu));
		const akhir = hasil.at(-1);
		if (akhir?.hari === h) akhir.peristiwa.push(p);
		else hasil.push({ hari: h, peristiwa: [p] });
	}
	return hasil;
}

/**
 * Tanggal setempat dari isian menjadi batas waktu UTC. Tanggal akhir ikut termasuk, jadi batasnya
 * awal hari berikutnya.
 */
export function batasWaktu(tanggal: string, akhir = false): string | null {
	const [t, b, h] = tanggal.split('-').map(Number);
	if (!t || !b || !h) return null;
	return new Date(t, b - 1, h + (akhir ? 1 : 0)).toISOString();
}

/** Zona waktu komputer ini, supaya waktu di PDF sama dengan di layar. */
export function zonaWaktu(saat = new Date()): { menit: number; nama: string } {
	const menit = -saat.getTimezoneOffset();
	const nama = { 420: 'WIB', 480: 'WITA', 540: 'WIT' }[menit];
	if (nama) return { menit, nama };
	const m = Math.abs(menit);
	const sisa = m % 60 ? `.${String(m % 60).padStart(2, '0')}` : '';
	return { menit, nama: `UTC${menit < 0 ? '-' : '+'}${Math.floor(m / 60)}${sisa}` };
}

const YA_TIDAK: Record<string, string> = { true: 'Ya', false: 'Tidak', '1': 'Ya', '0': 'Tidak' };

/** Isi lama atau baru siap baca. */
export function tampilIsi(kolom: string | null, isi: string | null): string {
	if (isi === null || isi === '') return 'kosong';
	if (kolom === 'is_required' || kolom === 'is_public') return YA_TIDAK[isi] ?? isi;
	if (kolom === 'status') return label('status_dataset', isi);
	if (kolom === 'period_type') return label('tipe_periode', isi);
	if (kolom === 'data_type') return label('tipe_data', isi);
	if (kolom === null || kolom === 'value') {
		if (isi in LABEL.status_nilai) return label('status_nilai', isi);
		// Kode berawalan nol tetap apa adanya.
		if (/^-?(0|[1-9]\d{0,14})(\.\d+)?$/.test(isi)) return formatAngka(Number(isi));
	}
	return isi;
}

/** Keterangan di belakang nama yang berubah. */
export function tampilRincian(b: BarisRincian): string {
	const kolom = b.kolom === null || b.kolom === 'value' ? '' : label('kolom_audit', b.kolom);
	const awal = kolom ? `${kolom}: ` : '';
	if (b.lama === null && b.baru === null) {
		return kolom
			? `${kolom} ${label('aksi_audit', b.aksi).toLowerCase()}`
			: label('aksi_audit', b.aksi).toLowerCase();
	}
	if (b.aksi === 'create') return awal + tampilIsi(b.kolom, b.baru);
	if (b.aksi === 'delete' || b.aksi === 'archive') {
		return `${label('aksi_audit', b.aksi).toLowerCase()}${b.lama ? ` (${awal}${tampilIsi(b.kolom, b.lama)})` : ''}`;
	}
	return `${awal}${tampilIsi(b.kolom, b.lama)} menjadi ${tampilIsi(b.kolom, b.baru)}`;
}
