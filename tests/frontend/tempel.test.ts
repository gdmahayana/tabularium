// SPDX-License-Identifier: AGPL-3.0-only
// Data sintetis saja (AGENTS.md aturan 7).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { pesanTempel, sebarkan, selTempelan } from '../../src/lib/tempel.ts';

test('beberapa sel Excel dibagi per baris dan kolom', () => {
	assert.deepEqual(selTempelan('32\t8\t9\r\n30\t\t7\r\n'), [
		['32', '8', '9'],
		['30', '', '7']
	]);
	assert.deepEqual(selTempelan('1\n2\n'), [['1'], ['2']]);
	assert.deepEqual(selTempelan('"BUM Desa\n""A"""\t5'), [['BUM Desa "A"', '5']]);
	assert.deepEqual(selTempelan('"A" Jaya\t5'), [['"A" Jaya', '5']]);
});

test('satu sel ditempel seperti biasa', () => {
	assert.equal(selTempelan('32'), null);
	assert.equal(selTempelan('32\r\n'), null);
	assert.equal(selTempelan('dua kata'), null);
});

test('tempelan disebar tanpa mengisi sel terkunci atau di luar tabel', () => {
	const isi: Record<string, string> = {};
	const h = sebarkan(
		[
			['1', '2', '3'],
			['4', '', '6']
		],
		{ baris: 1, kolom: 1 },
		{ baris: 3, kolom: 3 },
		(b, k, teks) => {
			if (b === 1 && k === 1) return false;
			isi[`${b}:${k}`] = teks;
			return true;
		}
	);
	assert.deepEqual(isi, { '1:2': '2', '2:1': '4', '2:2': '' });
	assert.deepEqual(h, { terisi: 2, dilewati: 1, diLuar: 2 });
	assert.match(pesanTempel(h), /2 sel terisi.*1 sel dilewati.*2 sel tidak muat/);
});
