// SPDX-License-Identifier: AGPL-3.0-only
import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { SyaratPeriode } from '../../src/lib/api.ts';
import {
	ringkasMetadata,
	syaratPeriode,
	tugasPeriode,
	tujuanTugas
} from '../../src/lib/langkah-kerja.ts';

function syarat(status: string, isi: Partial<SyaratPeriode> = {}): SyaratPeriode {
	return {
		periode: {
			id: 1,
			dataset_id: 7,
			period_value: '2026',
			version: 1,
			status,
			locked: false,
			updated_at: ''
		},
		dataset_name: 'Data Uji',
		ada_data: true,
		galat: 0,
		tanpa_catatan: 0,
		metadata: [],
		paket_ada: false,
		...isi
	} as SyaratPeriode;
}
const kurang = [
	{ bagian: 'dataset' as const, id: 7, nama: 'Data Uji', isian: ['klaster', 'klasifikasi'] },
	{ bagian: 'variabel' as const, id: 1, nama: 'A', isian: ['satuan'] },
	{ bagian: 'variabel' as const, id: 2, nama: 'B', isian: ['satuan'] }
];

test('draf: yang belum beres berurutan, tandai diperiksa menunggu', () => {
	const t = tugasPeriode(syarat('draf', { tanpa_catatan: 2, metadata: kurang }), 7);
	assert.deepEqual(
		t.map((x) => [x.judul, x.siap]),
		[
			['Beri catatan pada 2 peringatan', true],
			['Lengkapi metadata', true],
			['Tandai diperiksa', false]
		]
	);
	assert.equal(t[0]!.href, '/kualitas?dataset=7&periode=2026');
	assert.equal(ringkasMetadata(kurang), 'klaster dan klasifikasi; 2 variabel');
	assert.equal(
		ringkasMetadata([{ ...kurang[0]!, isian: ['klaster', 'klasifikasi', 'sumber'] }]),
		'klaster, klasifikasi, dan sumber'
	);
});

test('draf yang lengkap langsung bisa ditandai diperiksa', () => {
	const t = tugasPeriode(syarat('draf'), 7);
	assert.deepEqual(
		t.map((x) => [x.judul, x.siap, x.langkah?.ke]),
		[['Tandai diperiksa', true, 'diperiksa']]
	);
	assert.ok(syaratPeriode(syarat('draf')).every((x) => x.terpenuhi));
});

test('dataset tanpa data hanya punya langkah impor', () => {
	for (const s of [null, syarat('draf', { ada_data: false })]) {
		assert.deepEqual(
			tugasPeriode(s, 7).map((x) => [x.judul, x.href]),
			[['Impor data', '/pengumpulan?dataset=7']]
		);
	}
	assert.equal(tujuanTugas(null), 'Dataset ini belum punya data');
});

test('sesudah disetujui paket dibuat dulu, dan data yang diterima tidak punya langkah', () => {
	assert.deepEqual(
		tugasPeriode(syarat('disetujui'), 7).map((x) => [x.judul, x.siap]),
		[
			['Buat paket serah data', true],
			['Tandai diserahkan', false]
		]
	);
	assert.equal(tugasPeriode(syarat('disetujui', { paket_ada: true }), 7)[0]!.siap, true);
	assert.deepEqual(tugasPeriode(syarat('diterima'), 7), []);
});
