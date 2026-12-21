// SPDX-License-Identifier: AGPL-3.0-only
// Kop surat publikasi. Ini pengaturan tampilan (bukan data statistik), disimpan di perangkat ini.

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

export const KOP_BAWAAN: Kop = {
	baris1: 'PEMERINTAH KABUPATEN KARANGASEM',
	baris2: 'DINAS PEMBERDAYAAN MASYARAKAT DAN DESA',
	alamat: '',
	logo: '',
	penerbit: 'DPMD Kabupaten Karangasem'
};

export function bacaKop(): Kop {
	try {
		const t = localStorage.getItem(KUNCI);
		return t ? { ...KOP_BAWAAN, ...(JSON.parse(t) as Partial<Kop>) } : { ...KOP_BAWAAN };
	} catch {
		return { ...KOP_BAWAAN };
	}
}

export function simpanKop(k: Kop): void {
	localStorage.setItem(KUNCI, JSON.stringify(k));
}
