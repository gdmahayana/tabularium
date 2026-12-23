// SPDX-License-Identifier: AGPL-3.0-only
// Data sintetis saja (AGENTS.md aturan 7).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { ItemIsian } from '../../src/lib/api.ts';
import { akanDisimpan, kelompokIsian, ringkasIsian } from '../../src/lib/format-isian.ts';

const i = (lembar: string, status: ItemIsian['status']): ItemIsian => ({
	lembar,
	status,
	baris: 2,
	nama: 'Contoh',
	pesan: null
});

test('isian dikelompokkan per lembar tanpa mengubah urutan', () => {
	const k = kelompokIsian([i('Dataset', 'baru'), i('Variabel', 'baru'), i('Variabel', 'ada')]);
	assert.deepEqual(
		k.map((x) => [x.lembar, x.items.length]),
		[
			['Dataset', 1],
			['Variabel', 2]
		]
	);
});

test('ringkasan menyebut yang perlu diperbaiki lebih dulu', () => {
	const items = [i('Variabel', 'ada'), i('Variabel', 'baru'), i('Variabel', 'galat')];
	assert.equal(ringkasIsian(items), '1 perlu diperbaiki, 1 baru, 1 sudah ada');
	assert.equal(ringkasIsian([]), '');
});

test('satu kesalahan menahan seluruh berkas, dan yang sudah ada tidak dihitung', () => {
	assert.equal(akanDisimpan([i('A', 'baru'), i('A', 'dilengkapi'), i('A', 'ada')]), 2);
	assert.equal(akanDisimpan([i('A', 'baru'), i('A', 'galat')]), 0);
});
