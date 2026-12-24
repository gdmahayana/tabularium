// SPDX-License-Identifier: AGPL-3.0-only
// Data sintetis saja (AGENTS.md aturan 7).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
	bagiPeriode,
	namaBaris,
	pesanBerkas,
	petakanOtomatis,
	urutLembar
} from '../../src/lib/impor-bantu.ts';

const vars = [
	{ id: 1, code: 'jml_pns', name: 'Jumlah PNS' },
	{ id: 2, code: 'jml_pppk', name: 'Jumlah PPPK' }
];

test('kolom dipetakan hanya bila kode atau namanya sama', () => {
	assert.deepEqual(petakanOtomatis(['nama_opd', 'jumlah_pns', 'jml_pppk', 'jumlah'], vars), {
		jumlah_pns: 1,
		jml_pppk: 2
	});
	assert.deepEqual(petakanOtomatis(['jml_pns', 'jumlah_pns'], vars), { jml_pns: 1 });
});

test('satu berkas dibagi menurut kolom periode', () => {
	const baris = [
		{ tahun: 2025, n: 1 },
		{ tahun: 2024, n: 0 },
		{ tahun: '2025', n: 3 }
	];
	const { bagian, galat } = bagiPeriode(baris, 'tahun', 'tahunan');
	assert.equal(galat, null);
	assert.deepEqual(
		bagian.map((b) => [b.periode, b.baris.length, b.nomor]),
		[
			['2024', 1, [2]],
			['2025', 2, [1, 3]]
		]
	);
});

test('pesan memakai nomor baris di berkas', () => {
	assert.equal(pesanBerkas("Baris 2: kolom 'n' kosong", [1, 3]), "Baris 3: kolom 'n' kosong");
	assert.equal(
		pesanBerkas("Baris 1: kolom 'jml_pns' kosong", [4], { jml_pns: 'Jumlah PNS' }),
		"Baris 4: kolom 'Jumlah PNS' kosong"
	);
	const { bagian } = bagiPeriode([{ t: 2025 }, { t: 2024 }], 't', 'tahunan', [4, 6]);
	assert.deepEqual(
		bagian.map((b) => b.nomor),
		[[6], [4]]
	);
});

test('periode kosong atau salah tulis ditolak dengan nomor baris', () => {
	assert.match(
		bagiPeriode([{ t: 2025 }, { t: null }], 't', 'tahunan').galat ?? '',
		/^Baris 2: Periode wajib/
	);
	assert.match(bagiPeriode([{ t: '25' }], 't', 'tahunan').galat ?? '', /^Baris 1/);
});

test('nama baris angka dibaca sebagai teks', () => {
	assert.equal(namaBaris({ kode: 9901 }, 'kode'), '9901');
	assert.equal(namaBaris({ kode: null }, 'kode'), '');
	assert.equal(namaBaris({ kode: 1 }, ''), '');
});

test('lembar diurutkan seperti di berkas, bukan menurut abjad', () => {
	assert.deepEqual(urutLembar({ Isian: { index: 1 }, PKK: { index: 0 } }), ['PKK', 'Isian']);
});
