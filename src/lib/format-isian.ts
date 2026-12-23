// SPDX-License-Identifier: AGPL-3.0-only
// Pembantu tampilan impor isian (docs/spec/impor-isian.md). Aturannya ada di Rust.
import type { ItemIsian } from './api.ts';

export const STATUS_ISIAN: Record<ItemIsian['status'], string> = {
	baru: 'Baru',
	dilengkapi: 'Dilengkapi',
	ada: 'Sudah ada',
	galat: 'Perlu diperbaiki'
};

/** Isian per lembar, urut seperti diproses. */
export function kelompokIsian(items: ItemIsian[]): { lembar: string; items: ItemIsian[] }[] {
	const hasil: { lembar: string; items: ItemIsian[] }[] = [];
	for (const i of items) {
		const k = hasil.find((h) => h.lembar === i.lembar);
		if (k) k.items.push(i);
		else hasil.push({ lembar: i.lembar, items: [i] });
	}
	return hasil;
}

/** "3 baru, 1 sudah ada"; status yang tidak muncul tidak disebut. */
export function ringkasIsian(items: ItemIsian[]): string {
	return (['galat', 'baru', 'dilengkapi', 'ada'] as const)
		.map((s) => [items.filter((i) => i.status === s).length, s] as const)
		.filter(([n]) => n > 0)
		.map(([n, s]) => `${n} ${STATUS_ISIAN[s].toLowerCase()}`)
		.join(', ');
}

/** Yang akan tersimpan. Satu kesalahan menahan seluruh berkas. */
export function akanDisimpan(items: ItemIsian[]): number {
	if (items.some((i) => i.status === 'galat')) return 0;
	return items.filter((i) => i.status !== 'ada').length;
}
