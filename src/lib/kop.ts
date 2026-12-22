// SPDX-License-Identifier: AGPL-3.0-only
// Kop surat publikasi. Ini pengaturan tampilan (bukan data statistik), disimpan di perangkat ini.

import type { ProfilDaerah } from './api';

export interface Kop {
	baris1: string;
	baris2: string;
	alamat: string;
	/** Gambar logo sebagai data URL; kosong = kotak logo tidak dicetak. */
	logo: string;
	/** Nama yang menerbitkan, dicetak di catatan kaki. */
	penerbit: string;
}

const KUNCI = 'tabularium.kop';

/** Kop awal menurut daerah dan instansi di halaman Wilayah, sebelum diubah pengguna. */
export function kopBawaan(
	p: Pick<ProfilDaerah, 'nama_lengkap' | 'instansi' | 'singkatan'> | null
): Kop {
	return {
		baris1: p ? `PEMERINTAH ${p.nama_lengkap.toUpperCase()}` : '',
		baris2: p?.instansi.toUpperCase() ?? '',
		alamat: '',
		logo: '',
		penerbit: p ? `${p.singkatan} ${p.nama_lengkap}` : ''
	};
}

export function bacaKop(bawaan: Kop): Kop {
	try {
		const t = localStorage.getItem(KUNCI);
		return t ? { ...bawaan, ...(JSON.parse(t) as Partial<Kop>) } : { ...bawaan };
	} catch {
		return { ...bawaan };
	}
}

export function simpanKop(k: Kop): void {
	localStorage.setItem(KUNCI, JSON.stringify(k));
}
