// SPDX-License-Identifier: AGPL-3.0-only
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
	dariKopLama,
	judulStatistik,
	kopDari,
	namaLengkap,
	PROFIL_KOSONG
} from '../../src/lib/format-profil.ts';
import { kegiatanBaru } from '../../src/lib/format-metadata.ts';

const p = {
	...PROFIL_KOSONG,
	name: 'Dinas Contoh',
	short_name: 'Disco',
	region: 'Kota Uji',
	address: 'Jalan Uji 1'
};

test('kop disusun dari nama dan daerah, isian khusus didahulukan', () => {
	assert.deepEqual(kopDari(p), {
		baris1: 'PEMERINTAH KOTA UJI',
		baris2: 'DINAS CONTOH',
		alamat: 'Jalan Uji 1',
		logo: '',
		penerbit: 'Disco Kota Uji'
	});
	assert.equal(kopDari({ ...p, letterhead_1: 'Pemkot Uji' }).baris1, 'Pemkot Uji');
});

test('daerah tidak disebut dua kali', () => {
	assert.equal(namaLengkap(p), 'Dinas Contoh Kota Uji');
	assert.equal(namaLengkap({ ...p, name: 'Dinas Contoh Kota Uji' }), 'Dinas Contoh Kota Uji');
});

test('profil kosong tidak menyebut instansi mana pun', () => {
	assert.equal(judulStatistik(PROFIL_KOSONG), 'Statistik Sektoral');
	assert.equal(namaLengkap(PROFIL_KOSONG), '');
	assert.deepEqual(Object.values(kopDari(PROFIL_KOSONG)), ['', '', '', '', '']);
	assert.equal(kegiatanBaru(PROFIL_KOSONG).organizer, null);
	assert.equal(kegiatanBaru(PROFIL_KOSONG).coverage_area, null);
});

test('kegiatan baru memakai profil', () => {
	const k = kegiatanBaru(p);
	assert.equal(k.organizer, 'Dinas Contoh Kota Uji');
	assert.equal(k.coverage_area, 'Kota Uji');
	assert.equal(k.organizer_address, 'Jalan Uji 1');
});

test('kop lama di perangkat menjadi isian awal', () => {
	const lama = dariKopLama(JSON.stringify({ baris1: 'A', penerbit: 'B' }));
	assert.equal(lama.letterhead_1, 'A');
	assert.equal(lama.publisher, 'B');
	assert.deepEqual(dariKopLama(null), {});
	assert.deepEqual(dariKopLama('{rusak'), {});
});
