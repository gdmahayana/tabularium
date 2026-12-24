// SPDX-License-Identifier: AGPL-3.0-only
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pesanArsip, pindahkan } from '../../src/lib/format-arsip.ts';

test('pesan arsip hanya menyebut akibat yang ada', () => {
	const biasa = pesanArsip('dataset', 'Data PKK', { indikator: [], kolom_sdi: [] });
	assert.ok(biasa.includes('"Data PKK"') && biasa.includes('dipulihkan'));
	assert.ok(!biasa.includes('indikator') && !biasa.includes('SDI'));

	const banyak = pesanArsip('dataset', 'Data PKK', {
		indikator: ['A', 'B', 'C', 'D', 'E', 'F', 'G'],
		kolom_sdi: ['Jumlah Kader']
	});
	assert.ok(banyak.includes('7 indikator ikut diarsipkan: A, B, C, D, E, dan 2 lainnya.'));
	assert.ok(banyak.includes('Jumlah Kader'));
});

test('pindahkan menggeser satu butir tanpa mengubah daftar asal', () => {
	const asal = ['a', 'b', 'c'];
	assert.deepEqual(pindahkan(asal, 2, 0), ['c', 'a', 'b']);
	assert.deepEqual(pindahkan(asal, 0, 1), ['b', 'a', 'c']);
	assert.equal(pindahkan(asal, 0, -1), asal);
	assert.equal(pindahkan(asal, 2, 3), asal);
	assert.deepEqual(asal, ['a', 'b', 'c']);
});
