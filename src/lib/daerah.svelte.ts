// SPDX-License-Identifier: AGPL-3.0-only
// Daerah dan instansi yang dikelola aplikasi, dipakai bersama semua halaman (docs/spec/wilayah.md).

import { api, type ProfilDaerah } from './api';

export const daerah = $state<{ profil: ProfilDaerah | null; siap: boolean; galat: string }>({
	profil: null,
	siap: false,
	galat: ''
});

export async function muatDaerah(): Promise<void> {
	try {
		daerah.profil = await api.daerah.profil();
		daerah.siap = true;
	} catch (e) {
		daerah.galat = String(e);
	}
}
