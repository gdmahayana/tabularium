// SPDX-License-Identifier: AGPL-3.0-only
// Pembantu formulir indikator (docs/spec/indikator-lintas-dataset.md). Pemeriksaan akhir ada di Rust.
import type {
	DampakPeriode,
	HitungAcuan,
	IndicatorVariabel,
	PilihanHitung,
	Variable
} from './api.ts';

/** Satu bilangan di rumus: variabel sebuah dataset, atau jumlah baris sebuah daftar acuan. */
export interface BarisSumber {
	jenis: 'dataset' | 'acuan';
	/** Id dataset atau id daftar acuan. */
	asal_id: number;
	alias: string;
	/** Alias masih usulan aplikasi, jadi boleh diganti saat pilihannya berganti. */
	alias_otomatis: boolean;
	variable_id: number;
	aggregate: string;
	filter_text: string | null;
	period_offset: number;
	unit_kind: string;
}

/** Baris kosong dari nilai pilihan "dataset:3" atau "acuan:1". */
export function sumberDari(asal: string): BarisSumber {
	const [jenis, id] = asal.split(':');
	return {
		jenis: jenis === 'acuan' ? 'acuan' : 'dataset',
		asal_id: Number(id),
		alias: '',
		alias_otomatis: true,
		variable_id: 0,
		aggregate: 'sum',
		filter_text: null,
		period_offset: 0,
		unit_kind: ''
	};
}

export function barisSumber(
	ind: { variables: IndicatorVariabel[]; unit_counts: HitungAcuan[] },
	datasetVariabel: (id: number) => number
): BarisSumber[] {
	return [
		...ind.variables.map((v) => ({
			...sumberDari(`dataset:${datasetVariabel(v.variable_id)}`),
			alias: v.alias,
			alias_otomatis: false,
			variable_id: v.variable_id,
			aggregate: v.aggregate ?? 'sum',
			filter_text: v.filter_text ?? null,
			period_offset: v.period_offset ?? 0
		})),
		...ind.unit_counts.map((h) => ({
			...sumberDari(`acuan:${h.list_id}`),
			alias: h.alias,
			alias_otomatis: false,
			unit_kind: h.unit_kind
		}))
	];
}

export function keSumber(baris: BarisSumber[]): {
	variables: IndicatorVariabel[];
	unit_counts: HitungAcuan[];
} {
	return {
		variables: baris
			.filter((b) => b.jenis === 'dataset')
			.map((b) => ({
				variable_id: b.variable_id,
				alias: b.alias.trim(),
				aggregate: b.aggregate,
				filter_text: b.filter_text,
				period_offset: b.period_offset
			})),
		unit_counts: baris
			.filter((b) => b.jenis === 'acuan')
			.map((b) => ({ alias: b.alias.trim(), list_id: b.asal_id, unit_kind: b.unit_kind }))
	};
}

/** Alias yang bisa dibaca rumus dan belum dipakai baris lain: "Jumlah KK" menjadi jumlah_kk. */
export function aliasBaru(teks: string, lain: BarisSumber[]): string {
	const dasar =
		teks
			.toLowerCase()
			.replace(/[^a-z0-9]+/g, '_')
			.replace(/^_+|_+$/g, '')
			.replace(/^(?=\d)/, 'n_') || 'n';
	const dipakai = new Set(lain.map((b) => b.alias.trim()));
	let alias = dasar;
	for (let i = 2; dipakai.has(alias); i++) alias = `${dasar}_${i}`;
	return alias;
}

export function pilihVariabel(
	b: BarisSumber,
	v: Pick<Variable, 'id' | 'code'> | undefined,
	lain: BarisSumber[]
): BarisSumber {
	const alias = b.alias_otomatis ? (v ? aliasBaru(v.code, lain) : '') : b.alias;
	return { ...b, variable_id: v?.id ?? 0, alias };
}

export function hitunganPertama(
	pilihan: PilihanHitung[],
	listId: number
): PilihanHitung | undefined {
	return pilihan.find((h) => h.list_id === listId);
}

export function pilihHitungan(
	b: BarisSumber,
	h: PilihanHitung | undefined,
	lain: BarisSumber[]
): BarisSumber {
	if (!h) return b;
	const nama = h.unit_kind === 'item' ? h.list_name : h.unit_kind;
	return {
		...b,
		unit_kind: h.unit_kind,
		alias: b.alias_otomatis ? aliasBaru(`jumlah_${nama}`, lain) : b.alias
	};
}

/** Pesan untuk isian yang belum lengkap, atau null bila sudah bisa disimpan. */
export function periksaSumber(baris: BarisSumber[]): string | null {
	if (baris.some((b) => (b.jenis === 'dataset' ? !b.variable_id : !b.unit_kind)))
		return 'Pilih variabel untuk setiap bilangan, atau hapus barisnya.';
	if (baris.some((b) => !b.alias.trim())) return 'Isi alias untuk setiap bilangan.';
	if (!baris.some((b) => b.jenis === 'dataset'))
		return 'Pakai minimal satu variabel dari dataset. Jumlah baris daftar acuan saja tidak punya periode.';
	return null;
}

export function uraianHitungan(h: HitungAcuan, pilihan: PilihanHitung[]): string {
	const p = pilihan.find((x) => x.list_id === h.list_id && x.unit_kind === h.unit_kind);
	const yang = !p || h.unit_kind === 'item' ? '' : ` “${p.label}”`;
	return `${h.alias} = banyaknya baris${yang} di daftar acuan ${p?.list_name ?? `#${h.list_id}`}`;
}

/** Peringatan sebelum cara hitung diganti: hasil yang hilang, dan data yang sudah disetujui atau diserahkan. */
export function peringatanDampak(periode: DampakPeriode[]): string[] {
	const sebut = (p: DampakPeriode[]) => p.map((x) => x.period).join(', ');
	const hilang = periode.filter((p) => p.lama !== null && p.baru === null);
	const resmi = periode.filter((p) =>
		['disetujui', 'diserahkan', 'diterima'].includes(p.status ?? '')
	);
	const hasil: string[] = [];
	if (hilang.length)
		hasil.push(
			`Hasil ${sebut(hilang)} menjadi kosong karena bilangan yang dipakai belum lengkap di periode itu. Kalau hasil lamanya masih diperlukan, buat indikator baru saja.`
		);
	if (resmi.length)
		hasil.push(
			`Data ${sebut(resmi)} sudah disetujui atau diserahkan. Statusnya tidak berubah, jadi periksa apakah angka yang sudah dibagikan perlu diperbarui.`
		);
	return hasil;
}
