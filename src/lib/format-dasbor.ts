// SPDX-License-Identifier: AGPL-3.0-only
// Fungsi murni untuk dasbor Beranda dan publikasi website: format nilai, judul widget,
// serta isi CSV dan HTML. Tidak memanggil backend, sehingga bisa dites dengan node:test.

import type {
	DataWidget,
	IndikatorWidget,
	KesiapanDataset,
	LembarXlsx,
	WidgetInput
} from './api.ts';

const desimal = (n: number) =>
	new Intl.NumberFormat('id-ID', { minimumFractionDigits: n, maximumFractionDigits: n });

/** Banyaknya angka di belakang koma menurut ukuran indikator. */
export function digit(ind: Pick<IndikatorWidget, 'measure' | 'unit'>): number {
	if (ind.measure === 'jumlah') return 0;
	if (ind.measure === 'persentase' || ind.unit === 'persen') return 1;
	return 2;
}

/** Indikator tanpa jenis ukuran ditulis sesuai angkanya: 82 atau 1.250,5, bukan 82,00. */
function teksAngka(v: number, ind: Pick<IndikatorWidget, 'measure' | 'unit'>): string {
	if (!ind.measure && ind.unit !== 'persen')
		return new Intl.NumberFormat('id-ID', { maximumFractionDigits: 2 }).format(v);
	return desimal(digit(ind)).format(v);
}

/** Nilai indikator untuk dibaca orang: 74,7%, 81,18, 56 desa. Kosong = tanda pisah. */
export function formatNilai(
	v: number | null | undefined,
	ind: Pick<IndikatorWidget, 'measure' | 'unit'>,
	denganSatuan = true
): string {
	if (v === null || v === undefined || !Number.isFinite(v)) return '—';
	const teks = teksAngka(v, ind);
	if (ind.measure === 'persentase' || ind.unit === 'persen') return teks + '%';
	if (ind.measure === 'selisih') {
		const bertanda = (v > 0 ? '+' : v < 0 ? '−' : '') + desimal(digit(ind)).format(Math.abs(v));
		return denganSatuan && ind.unit ? `${bertanda} ${ind.unit}` : bertanda;
	}
	if (denganSatuan && (ind.measure === 'jumlah' || !ind.measure) && ind.unit)
		return `${teks} ${ind.unit}`;
	return teks;
}

/** Kalimat perubahan dibanding periode lalu, mis. "naik 42,7 poin dari 2025 (32,0%)". */
export function teksPerubahan(
	sekarang: number | null | undefined,
	lalu: number | null | undefined,
	periodeLalu: string | null | undefined,
	ind: Pick<IndikatorWidget, 'measure' | 'unit'>
): string | null {
	if (sekarang == null || lalu == null || !periodeLalu) return null;
	const d = sekarang - lalu;
	const satuan =
		ind.measure === 'persentase' || ind.unit === 'persen'
			? ' poin'
			: ind.measure === 'jumlah' || !ind.measure
				? ''
				: ' poin';
	const besar = teksAngka(Math.abs(d), ind) + satuan;
	const arah = Math.abs(d) < 1e-9 ? 'tetap' : d > 0 ? `naik ${besar}` : `turun ${besar}`;
	return `${arah} dari ${periodeLalu} (${formatNilai(lalu, ind)})`;
}

const BENTUK: Record<string, string> = {
	kartu: 'Kartu angka',
	batang: 'Grafik batang per rincian',
	tren: 'Tren antarperiode',
	tabel: 'Tabel rincian'
};

export function labelBentuk(kind: string): string {
	return BENTUK[kind] ?? kind;
}

/** " per kecamatan", " per OPD", atau kosong bila datanya tanpa acuan. */
function perRincian(w: DataWidget): string {
	return w.rincian_label ? ` per ${w.rincian_label}` : '';
}

/** Nama daerah ("Kabupaten X") bila totalnya sebuah kabupaten/kota; null untuk daftar lain. */
export function daerahWidget(w: DataWidget): string | null {
	return w.total && /^(Kabupaten|Kota) /.test(w.total.name) ? w.total.name : null;
}

/** Label garis rujukan di grafik batang: "Kabupaten", "Kota", atau nama totalnya. */
export function labelTotal(w: DataWidget): string {
	return daerahWidget(w)?.split(' ')[0] ?? w.total?.name ?? '';
}

/** Judul kolom nama baris pada tabel dan berkas ekspor. */
export function kolomBaris(w: DataWidget): string {
	return w.rincian_label === 'kecamatan' ? 'Wilayah' : (w.rincian_label ?? 'Data');
}

/** Judul widget: judul isian operator, atau dibentuk dari indikator dan bentuknya. */
export function judulWidget(w: DataWidget, period: string | null): string {
	if (w.widget.title) return w.widget.title;
	const nama = w.indikator.map((i) => i.name);
	switch (w.widget.kind) {
		case 'batang':
			return `${nama[0] ?? 'Indikator'}${perRincian(w)}${period ? `, ${period}` : ''}`;
		case 'tren':
			return `Tren ${nama[0] ?? 'indikator'}`;
		case 'tabel':
			return `Ringkasan${perRincian(w)}${period ? `, ${period}` : ''}`;
		default:
			return nama[0] ?? 'Indikator';
	}
}

/** Baris tabel rincian (+ baris total di akhir) untuk widget. */
export interface BarisTabel {
	nama: string;
	nilai: (number | null)[];
	total: boolean;
}

export function barisTabel(w: DataWidget): BarisTabel[] {
	const baris: BarisTabel[] = w.rincian.map((k) => ({
		nama: k.name,
		nilai: k.nilai,
		total: false
	}));
	if (w.total) baris.push({ nama: w.total.name, nilai: w.total.nilai, total: true });
	return baris;
}

function selCsv(t: string): string {
	return /[";\n\r]/.test(t) ? `"${t.replaceAll('"', '""')}"` : t;
}

/** Angka mentah untuk berkas data (titik desimal, tanpa pemisah ribuan); kosong = sel kosong. */
function angkaMentah(v: number | null): string {
	return v === null || !Number.isFinite(v) ? '' : String(Math.round(v * 1e6) / 1e6);
}

/**
 * CSV satu widget, pemisah titik koma (dibuka benar oleh Excel berbahasa Indonesia).
 * Baris pertama: judul kolom; angka memakai titik desimal agar bisa diolah ulang.
 */
export function csvWidget(w: DataWidget, period: string | null): string {
	const kolom = [
		kolomBaris(w),
		...w.indikator.map((i) => (i.unit ? `${i.name} (${i.unit})` : i.name))
	];
	const baris =
		w.widget.kind === 'tren'
			? (w.tren[0] ?? []).map((t) => [t.period, angkaMentah(t.nilai)])
			: barisTabel(w).map((b) => [b.nama, ...b.nilai.map(angkaMentah)]);
	if (w.widget.kind === 'tren') kolom[0] = 'Periode';
	const kepala = [`# ${judulWidget(w, period)}`, `# Sumber: ${w.sumber.join('; ')}`];
	return (
		[...kepala, kolom.map(selCsv).join(';'), ...baris.map((r) => r.map(selCsv).join(';'))].join(
			'\r\n'
		) + '\r\n'
	);
}

function esc(t: string): string {
	return t
		.replaceAll('&', '&amp;')
		.replaceAll('<', '&lt;')
		.replaceAll('>', '&gt;')
		.replaceAll('"', '&quot;');
}

/** Tabel HTML siap tempel ke halaman website (gaya sebaris, tanpa skrip). */
export function htmlWidget(w: DataWidget, period: string | null): string {
	const th = 'style="border:1px solid #999;padding:4px 8px;background:#f2f2f2;text-align:left"';
	const td = 'style="border:1px solid #999;padding:4px 8px;text-align:right"';
	const tdn = 'style="border:1px solid #999;padding:4px 8px;text-align:left"';
	const kepala =
		w.widget.kind === 'tren'
			? ['Periode', w.indikator[0]?.name ?? '']
			: [kolomBaris(w), ...w.indikator.map((i) => i.name)];
	const baris =
		w.widget.kind === 'tren'
			? (w.tren[0] ?? []).map((t) => [
					t.period,
					formatNilai(t.nilai, w.indikator[0] ?? { measure: null, unit: null }, false)
				])
			: barisTabel(w).map((b) => [
					b.nama,
					...b.nilai.map((v, i) =>
						formatNilai(v, w.indikator[i] ?? { measure: null, unit: null }, false)
					)
				]);
	const isi = baris
		.map((r) => `<tr>${r.map((c, i) => `<td ${i === 0 ? tdn : td}>${esc(c)}</td>`).join('')}</tr>`)
		.join('\n');
	return [
		`<table style="border-collapse:collapse;font-family:sans-serif;font-size:14px">`,
		`<caption style="text-align:left;font-weight:bold;padding:4px 0">${esc(judulWidget(w, period))}</caption>`,
		`<thead><tr>${kepala.map((k) => `<th ${th}>${esc(k)}</th>`).join('')}</tr></thead>`,
		`<tbody>\n${isi}\n</tbody>`,
		`</table>`,
		`<p style="font-family:sans-serif;font-size:12px;color:#555">Sumber: ${esc(w.sumber.join('; '))}</p>`
	].join('\n');
}

/** Lembar Excel satu widget (angka tetap angka). */
export function lembarWidget(w: DataWidget, period: string | null, nomor: number): LembarXlsx {
	const tren = w.widget.kind === 'tren';
	return {
		name: `${nomor}. ${judulWidget(w, period)}`.slice(0, 31),
		title: judulWidget(w, period),
		notes: [`Sumber: ${w.sumber.join('; ')}`],
		columns: [
			tren ? 'Periode' : kolomBaris(w),
			...w.indikator.map((i) => (i.unit ? `${i.name} (${i.unit})` : i.name))
		],
		rows: tren
			? (w.tren[0] ?? []).map((t) => [t.period, t.nilai])
			: barisTabel(w).map((b) => [b.nama, ...b.nilai])
	};
}

/** Nama berkas aman: huruf kecil, angka, tanda hubung. */
export function namaBerkas(t: string): string {
	return (
		t
			.normalize('NFKD')
			.replace(/[\u0300-\u036f]/g, '')
			.toLowerCase()
			.replace(/[^a-z0-9]+/g, '-')
			.replace(/^-+|-+$/g, '')
			.slice(0, 60) || 'berkas'
	);
}

export interface KelompokWidget {
	dataset_id: number | null;
	nama: string;
	status: string | null;
	widgets: DataWidget[];
}

/**
 * Kelompokkan widget menurut dataset pertamanya, urut sesuai widget pertama tiap kelompok.
 * Dipakai Beranda agar dasbor tetap rapi untuk banyak dataset.
 */
export function kelompokWidget(
	widgets: DataWidget[],
	kesiapan: KesiapanDataset[]
): KelompokWidget[] {
	const peta = new Map<number | null, KelompokWidget>();
	for (const w of widgets) {
		const id = w.dataset_ids[0] ?? null;
		let k = peta.get(id);
		if (!k) {
			const ds = kesiapan.find((d) => d.dataset_id === id);
			k = { dataset_id: id, nama: ds?.name ?? 'Lainnya', status: ds?.status ?? null, widgets: [] };
			peta.set(id, k);
		}
		k.widgets.push(w);
	}
	return [...peta.values()];
}

/**
 * Susunan widget standar, sama untuk setiap dataset: kartu untuk (maks.) 4 indikator, batang per
 * rincian (bila ada) dan tren untuk indikator utama, lalu tabel ringkasan (maks. 8 indikator).
 * Indikator utama = indikator bersatuan persen pertama, atau indikator pertama.
 */
export function widgetStandar(
	inds: { id: number; unit: string | null; archived_at?: string | null }[],
	adaRincian = true
): WidgetInput[] {
	const aktif = inds.filter((i) => !i.archived_at);
	const persen = (u: string | null) => /persen|%/i.test(u ?? '');
	const urut = [...aktif.filter((i) => persen(i.unit)), ...aktif.filter((i) => !persen(i.unit))];
	const utama = urut[0];
	if (!utama) return [];
	const hasil: WidgetInput[] = urut.slice(0, 4).map((i) => ({
		kind: 'kartu',
		size: 'kecil',
		title: null,
		indicator_ids: [i.id]
	}));
	if (adaRincian)
		hasil.push({ kind: 'batang', size: 'sedang', title: null, indicator_ids: [utama.id] });
	hasil.push({ kind: 'tren', size: 'sedang', title: null, indicator_ids: [utama.id] });
	if (urut.length > 1)
		hasil.push({
			kind: 'tabel',
			size: 'lebar',
			title: null,
			indicator_ids: urut.slice(0, 8).map((i) => i.id)
		});
	return hasil;
}

/** Widget yang tampil untuk satu dataset: semua widget yang memakai dataset itu. */
export function widgetDataset(widgets: DataWidget[], datasetId: number | null): DataWidget[] {
	return datasetId === null ? [] : widgets.filter((w) => w.dataset_ids.includes(datasetId));
}
