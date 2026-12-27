// SPDX-License-Identifier: AGPL-3.0-only
// Pembantu tampilan metadata (docs/spec/metadata.md). Aturan lengkap atau tidaknya ada di Rust.

import type { KekuranganMetadata, Kegiatan, ProfilInstansi } from './api.ts';
import { namaLengkap } from './format-profil.ts';

/**
 * Usulan produsen dan pengompilasi menurut sumber. Data Prodeskel, Siskeudes, dan SID diisi
 * pemerintah desa, instansi pemakai hanya mengompilasi. Sumber lain tidak diusulkan apa pun.
 */
export function usulanProdusen(
	sumber: string | null,
	profil: Readonly<ProfilInstansi>
): { primary_producer: string; compiler: string } | null {
	if (!/prodeskel|siskeudes|\bsid\b|sistem informasi desa/i.test(sumber ?? '')) return null;
	return { primary_producer: 'Pemerintah desa', compiler: namaLengkap(profil) };
}

/** Halaman tempat bagian yang kurang bisa dilengkapi. */
export function tautanKekurangan(k: KekuranganMetadata, datasetId: number): string {
	if (k.bagian === 'kegiatan') return `/kegiatan?id=${k.id}`;
	if (k.bagian === 'indikator') return `/intelijen?indikator=${k.id}`;
	if (k.bagian === 'variabel') return `/katalog/${datasetId}?tab=variabel`;
	return `/katalog/${datasetId}?tab=metadata`;
}

const kosongJadiNull = (v: unknown) => (typeof v === 'string' && v.trim() === '' ? null : v);

/** Isian formulir yang dikosongkan disimpan sebagai belum diisi, bukan teks kosong. */
export function rapikan<T extends object>(isian: T): T {
	return Object.fromEntries(Object.entries(isian).map(([k, v]) => [k, kosongJadiNull(v)])) as T;
}

export function kegiatanBaru(profil: Readonly<ProfilInstansi>): Kegiatan {
	return {
		id: null,
		title: '',
		activity_year: null,
		collection_way: 'kompilasi',
		sector: null,
		recommendation_no: null,
		organizer: namaLengkap(profil) || null,
		organizer_address: profil.address || null,
		responsible_unit: null,
		responsible_person: null,
		background: null,
		objective: null,
		schedule: null,
		frequency: 'Tahunan',
		coverage_area: profil.region || null,
		collection_method: null,
		collection_tool: null,
		observation_unit: null,
		quality_control: null,
		presentation_level: null,
		release_plan: null,
		datasets: [],
		kurang: []
	};
}
