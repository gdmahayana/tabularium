// SPDX-License-Identifier: AGPL-3.0-only
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { MENU_UTAMA, MENU_BAWAH, menuAktif } from '../../src/lib/navigasi.ts';

test('menu mengikuti empat tahap siklus SDD', () => {
	const judul = MENU_UTAMA.map((k) => k.judul).filter(Boolean);
	assert.deepEqual(judul, ['Perencanaan', 'Pengumpulan', 'Pemeriksaan', 'Penyebarluasan']);
});

test('setiap item punya halaman atau keterangan tahap, tidak keduanya', () => {
	for (const it of [...MENU_UTAMA.flatMap((k) => k.item), ...MENU_BAWAH]) {
		assert.ok(Boolean(it.href) !== Boolean(it.tahap), it.label);
	}
});

test('menu Integrasi Data sudah tidak ada', () => {
	const semua = [...MENU_UTAMA.flatMap((k) => k.item), ...MENU_BAWAH].map((i) => i.label);
	assert.ok(!semua.some((l) => l.includes('Integrasi')));
});

test('penanda menu aktif', () => {
	assert.equal(menuAktif('/', '/'), true);
	assert.equal(menuAktif('/', '/katalog'), false);
	assert.equal(menuAktif('/katalog', '/katalog/3'), true);
	assert.equal(menuAktif('/katalog', '/katalogx'), false);
});
