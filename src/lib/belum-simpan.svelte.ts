// SPDX-License-Identifier: AGPL-3.0-only
// Penjaga isian yang belum disimpan. Halaman mendaftarkan pemeriksanya; perpindahan tab, menu, dan
// pilihan lewat `tanyaDulu`. Dialognya satu, dipasang di +layout.svelte.
import { onDestroy } from 'svelte';

const pemeriksa = new Set<() => boolean>();

/** Perpindahan yang menunggu jawaban operator. */
export const tunda = $state<{ aksi: (() => unknown) | null }>({ aksi: null });

/** Panggil saat komponen dibuat. `berubah` mengembalikan true selama ada isian yang belum disimpan. */
export function jagaIsian(berubah: () => boolean): void {
	pemeriksa.add(berubah);
	onDestroy(() => pemeriksa.delete(berubah));
}

export const adaBelumSimpan = (): boolean => [...pemeriksa].some((f) => f());

/** Jalankan `aksi` sekarang, atau sesudah operator setuju membuang isiannya. */
export function tanyaDulu(aksi: () => unknown): void {
	if (adaBelumSimpan()) tunda.aksi = aksi;
	else aksi();
}
