// SPDX-License-Identifier: AGPL-3.0-only
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
	akibatPerbaikan,
	bacaAngka,
	bacaIsian,
	berubah,
	kelompokkan,
	tampilNilai,
	teksSel
} from '../../src/lib/format-kualitas.ts';
import type { SelTersimpan, Temuan } from '../../src/lib/api.ts';

test('angka gaya Indonesia dan salinan Excel dibaca benar', () => {
	const kasus: [string, number | null][] = [
		['1.234', 1234],
		['1.234.567,5', 1234567.5],
		['79,63', 79.63],
		['79.63', 79.63],
		['0.500', 0.5],
		['-3', -3],
		['0', 0],
		['1,2,3', null],
		['12 desa', null],
		[' 7 ', 7],
		['32\t8\t9', null],
		['1 234', null]
	];
	for (const [teks, n] of kasus) assert.equal(bacaAngka(teks), n, teks);
});

test('sel dikosongkan menjadi kosong, bukan nol', () => {
	assert.deepEqual(bacaIsian(' ', 'integer'), {
		value_status: 'kosong',
		value_num: null,
		value_text: null
	});
	assert.equal((bacaIsian('0', 'integer') as { value_num: number }).value_num, 0);
});

test('status nilai bisa diketik, dan galat isian ditolak', () => {
	assert.equal(
		(bacaIsian('tidak berlaku', 'integer') as { value_status: string }).value_status,
		'tidak_berlaku'
	);
	assert.ok('galat' in bacaIsian('abc', 'decimal'));
	assert.ok('galat' in bacaIsian('1,5', 'integer'));
	assert.ok('galat' in bacaIsian('21-12-2026', 'date'));
	assert.ok('galat' in bacaIsian('2026-02-30', 'date'));
	assert.ok(!('galat' in bacaIsian('2026-02-28', 'date')));
	assert.deepEqual(bacaIsian('Maju', 'category'), {
		value_status: 'terisi',
		value_num: null,
		value_text: 'Maju'
	});
});

test('teks awal sel yang tidak disentuh tidak pernah dianggap berubah', () => {
	const sel: [SelTersimpan | undefined, string][] = [
		[undefined, 'integer'],
		[{ status: 'terisi', nilai: 1234 }, 'integer'],
		[{ status: 'terisi', nilai: 79.635 }, 'decimal'],
		[{ status: 'terisi', nilai: 1234567.25 }, 'decimal'],
		[{ status: 'terisi', nilai: 'Mandiri' }, 'category'],
		[{ status: 'kosong', nilai: null }, 'integer'],
		[{ status: 'tidak_berlaku', nilai: null }, 'integer']
	];
	for (const [s, tipe] of sel) {
		const baru = bacaIsian(teksSel(s), tipe);
		assert.ok(!('galat' in baru));
		assert.equal(berubah(s, baru), false, JSON.stringify(s));
	}
});

test('temuan dikelompokkan per aturan dan tingkat', () => {
	const t = (rule_id: number, severity: 'warning' | 'fail', note: string | null) =>
		({ rule_id, severity, note, judul_aturan: 'x' }) as Temuan;
	const k = kelompokkan([
		t(1, 'fail', null),
		t(1, 'warning', null),
		t(1, 'warning', 'ok'),
		t(2, 'warning', 'ok')
	]);
	assert.deepEqual(
		k.map((x) => [x.rule_id, x.severity, x.temuan.length, x.tanpaCatatan]),
		[
			[1, 'fail', 1, 0],
			[1, 'warning', 2, 1],
			[2, 'warning', 1, 0]
		]
	);
});

test('tampilan nilai dan akibat perbaikan', () => {
	assert.equal(tampilNilai(null, null), 'belum ada');
	assert.equal(tampilNilai('kosong', null), 'Kosong');
	assert.equal(tampilNilai('terisi', '1234.5'), '1.234,5');
	assert.equal(tampilNilai('terisi', 'Maju'), 'Maju');
	assert.equal(akibatPerbaikan('draf'), null);
	assert.match(akibatPerbaikan('diserahkan') ?? '', /versi naik/);
});
