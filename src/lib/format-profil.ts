// SPDX-License-Identifier: AGPL-3.0-only
// Teks yang disusun dari Profil instansi (docs/spec/profil-instansi.md).
import type { ProfilInstansi } from './api.ts';

export interface Kop {
	baris1: string;
	baris2: string;
	alamat: string;
	/** Gambar logo sebagai data URL; kosong = kotak logo tidak dicetak. */
	logo: string;
	/** Nama yang menerbitkan, dicetak di catatan kaki. */
	penerbit: string;
}

export const PROFIL_KOSONG: ProfilInstansi = {
	name: '',
	short_name: '',
	region: '',
	approver_position: '',
	address: '',
	logo: '',
	letterhead_1: '',
	letterhead_2: '',
	publisher: ''
};

/** Nama diikuti daerah, kecuali daerahnya sudah disebut di dalam nama. */
function denganDaerah(nama: string, daerah: string): string {
	if (!nama || nama.toLowerCase().includes(daerah.toLowerCase())) return nama;
	return `${nama} ${daerah}`;
}

type Profil = Readonly<ProfilInstansi>;

/** "Dinas Contoh Kabupaten Contoh"; kosong bila profil belum diisi. */
export const namaLengkap = (p: Profil): string => denganDaerah(p.name, p.region);

/** Judul bawaan, mis. "Statistik Sektoral DISCO". */
export const judulStatistik = (p: Profil): string =>
	`Statistik Sektoral ${p.short_name || p.name}`.trim();

/** Kop publikasi: isian khusus bila ada, selain itu disusun dari nama dan daerah. */
export function kopDari(p: Profil): Kop {
	return {
		baris1: p.letterhead_1 || (p.region ? `PEMERINTAH ${p.region.toUpperCase()}` : ''),
		baris2: p.letterhead_2 || p.name.toUpperCase(),
		alamat: p.address,
		logo: p.logo,
		penerbit: p.publisher || denganDaerah(p.short_name || p.name, p.region)
	};
}

/**
 * Kop yang dulu disimpan per perangkat di halaman Publikasi, menjadi isian awal profil supaya
 * tidak perlu diketik ulang.
 */
export function dariKopLama(teks: string | null): Partial<ProfilInstansi> {
	if (!teks) return {};
	try {
		const k = JSON.parse(teks) as Partial<Kop>;
		return {
			letterhead_1: k.baris1 ?? '',
			letterhead_2: k.baris2 ?? '',
			address: k.alamat ?? '',
			logo: k.logo ?? '',
			publisher: k.penerbit ?? ''
		};
	} catch {
		return {};
	}
}
