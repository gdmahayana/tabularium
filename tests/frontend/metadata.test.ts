// SPDX-License-Identifier: AGPL-3.0-only
import test from 'node:test';
import assert from 'node:assert/strict';
import { rapikan, tautanKekurangan, usulanProdusen } from '../../src/lib/format-metadata.ts';
import { PROFIL_KOSONG } from '../../src/lib/format-profil.ts';

test('sumber dari aplikasi desa mengusulkan pemerintah desa sebagai produsen', () => {
	const p = { ...PROFIL_KOSONG, name: 'Dinas Contoh', region: 'Kota Uji' };
	for (const s of ['Prodeskel', 'Siskeudes 2026', 'SID', 'Sistem Informasi Desa'])
		assert.equal(usulanProdusen(s, p)?.primary_producer, 'Pemerintah desa', s);
	for (const s of [null, '', 'Laporan bidang', 'Residu']) assert.equal(usulanProdusen(s, p), null);
	assert.equal(usulanProdusen('SID', p)?.compiler, 'Dinas Contoh Kota Uji');
});

test('isian yang dikosongkan menjadi null, nilai lain tetap', () => {
	assert.deepEqual(rapikan({ a: '  ', b: 'x', c: 0, d: false }), {
		a: null,
		b: 'x',
		c: 0,
		d: false
	});
});

test('kekurangan mengarah ke halaman yang benar', () => {
	const k = (bagian: 'dataset' | 'kegiatan' | 'variabel' | 'indikator') =>
		tautanKekurangan({ bagian, id: 5, nama: '', isian: [] }, 2);
	assert.equal(k('kegiatan'), '/kegiatan?id=5');
	assert.equal(k('indikator'), '/intelijen?indikator=5');
	assert.equal(k('variabel'), '/katalog/2?tab=variabel');
	assert.equal(k('dataset'), '/katalog/2?tab=metadata');
});
