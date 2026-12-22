// SPDX-License-Identifier: AGPL-3.0-only
// Data sintetis saja (AGENTS.md aturan 7).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { BarisRincian, Peristiwa } from '../../src/lib/api.ts';
import {
	batasWaktu,
	perHari,
	tampilIsi,
	tampilRincian,
	zonaWaktu
} from '../../src/lib/format-riwayat.ts';

const p = (id: number, waktu: Date) => ({ id, waktu: waktu.toISOString() }) as Peristiwa;
const b = (ubah: Partial<BarisRincian>): BarisRincian => ({
	objek: 'Desa A',
	aksi: 'update',
	kolom: 'value',
	lama: null,
	baru: null,
	...ubah
});

test('peristiwa dikelompokkan menurut hari setempat', () => {
	const k = perHari([
		p(3, new Date(2026, 11, 22, 0, 5)),
		p(2, new Date(2026, 11, 21, 23, 55)),
		p(1, new Date(2026, 11, 21, 8, 0))
	]);
	assert.deepEqual(
		k.map((x) => x.peristiwa.map((y) => y.id)),
		[[3], [2, 1]]
	);
	assert.match(k[0].hari, /22 Desember 2026/);
});

test('tanggal akhir ikut termasuk', () => {
	assert.equal(batasWaktu('2026-12-31', true), new Date(2027, 0, 1).toISOString());
	assert.equal(batasWaktu('2026-12-31'), new Date(2026, 11, 31).toISOString());
	assert.equal(batasWaktu(''), null);
});

test('zona waktu Indonesia disebut namanya', () => {
	const saat = (menit: number) => ({ getTimezoneOffset: () => -menit }) as Date;
	assert.deepEqual(zonaWaktu(saat(480)), { menit: 480, nama: 'WITA' });
	assert.equal(zonaWaktu(saat(330)).nama, 'UTC+5.30');
	assert.equal(zonaWaktu(saat(-180)).nama, 'UTC-3');
});

test('isi lama dan baru terbaca', () => {
	assert.equal(tampilRincian(b({ lama: '1250', baru: '1300' })), '1.250 menjadi 1.300');
	assert.equal(tampilRincian(b({ lama: null, baru: '5' })), 'kosong menjadi 5');
	assert.equal(
		tampilRincian(b({ kolom: 'status', lama: 'draf', baru: 'diperiksa' })),
		'Status: Draf menjadi Diperiksa'
	);
	assert.equal(tampilRincian(b({ kolom: 'Nama' })), 'Nama diubah');
	assert.equal(tampilRincian(b({ aksi: 'create', kolom: null, baru: 'kosong' })), 'Kosong');
	assert.equal(tampilIsi('value', '007'), '007');
	assert.equal(tampilIsi('is_required', 'true'), 'Ya');
});
