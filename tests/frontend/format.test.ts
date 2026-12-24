// SPDX-License-Identifier: AGPL-3.0-only
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { formatWaktu, hariIni, judulCadangan, namaDariJalur } from '../../src/lib/format.ts';

test('hari ini mengikuti jam komputer, bukan UTC', () => {
	assert.equal(hariIni(new Date(2026, 0, 2, 0, 30)), '2026-01-02');
	assert.equal(hariIni(new Date(2026, 10, 12, 23, 59)), '2026-11-12');
});

test('nama berkas dari jalur Linux dan Windows', () => {
	assert.equal(namaDariJalur('/data/backups/a.sqlite'), 'a.sqlite');
	assert.equal(namaDariJalur('C:\\Data\\backups\\a.sqlite'), 'a.sqlite');
});

test('cadangan ditampilkan dengan waktu setempat dan tanda sebelum pemulihan', () => {
	const saat = formatWaktu('2026-01-02T03:04:05Z');
	assert.equal(judulCadangan('/b/tabularium_20260102_030405.sqlite'), saat);
	assert.equal(
		judulCadangan('C:\\b\\sebelum_restore_tabularium_20260102_030405.sqlite'),
		`${saat}, dibuat otomatis sebelum pemulihan`
	);
	assert.equal(judulCadangan('/b/salinan.sqlite'), 'salinan.sqlite');
});
