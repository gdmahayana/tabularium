// SPDX-License-Identifier: AGPL-3.0-only
// Profil instansi yang dipakai bersama semua halaman. Dimuat sekali di +layout.svelte.
import { api, type ProfilTersimpan } from './api.ts';
import { dariKopLama, PROFIL_KOSONG } from './format-profil.ts';

const KOP_LAMA = 'tabularium.kop';

export const profil = $state<ProfilTersimpan & { termuat: boolean }>({
	...PROFIL_KOSONG,
	is_saved: false,
	termuat: false
});

let proses: Promise<void> | null = null;

async function ambil(): Promise<void> {
	const p = await api.profil.ambil();
	const lama = p.is_saved ? {} : dariKopLama(localStorage.getItem(KOP_LAMA));
	Object.assign(profil, p, lama, { termuat: true });
}

/** Tunggu profil termuat. `ulang` membaca lagi sesudah profil disimpan. */
export function muatProfil(ulang = false): Promise<void> {
	if (!proses || ulang) {
		proses = ambil().catch((e: unknown) => {
			proses = null;
			throw e;
		});
	}
	return proses;
}
