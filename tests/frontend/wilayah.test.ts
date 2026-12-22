// SPDX-License-Identifier: AGPL-3.0-only
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { BedaWilayah, Wilayah } from '../../src/lib/api.ts';
import {
	keteranganBeda,
	kodeBertitik,
	pilihanAwal,
	ringkasIsi,
	saringWilayah
} from '../../src/lib/format-wilayah.ts';
import { kopBawaan } from '../../src/lib/kop.ts';
import { kegiatanBaru } from '../../src/lib/format-metadata.ts';

const w = (
	id: number,
	kode: string,
	nama: string,
	jenis: Wilayah['jenis'],
	kecamatan: string,
	valid_to: string | null = null
): Wilayah => ({ id, kode, nama, jenis, kecamatan, valid_to });
const DAFTAR = [
	w(1, '990101', 'Utara', 'kecamatan', 'Utara'),
	w(2, '9901012001', 'Sukamaju', 'desa', 'Utara'),
	w(3, '9901012002', 'Lama', 'desa', 'Utara', '2026-01-01'),
	w(4, '990102', 'Selatan', 'kecamatan', 'Selatan'),
	w(5, '9901022001', 'Purwa', 'desa', 'Selatan')
];

test('kode ditulis bertitik dan isi daerah diringkas tanpa angka nol', () => {
	assert.equal(kodeBertitik('9901012001'), '99.01.01.2001');
	assert.equal(kodeBertitik('990101'), '99.01.01');
	assert.equal(kodeBertitik(null), '');
	assert.equal(ringkasIsi({ kecamatan: 4, desa: 0, kelurahan: 43 }), '4 kecamatan, 43 kelurahan');
});

test('saringan menyertakan kecamatan dari desa yang cocok', () => {
	const id = (c: string, k = '', n = false) => saringWilayah(DAFTAR, c, k, n).map((x) => x.id);
	assert.deepEqual(id(''), [1, 2, 4, 5]);
	assert.deepEqual(id('', '', true), [1, 2, 3, 4, 5]);
	assert.deepEqual(id('suka'), [1, 2]);
	assert.deepEqual(id('99.01.02'), [4, 5]);
	assert.deepEqual(id('', 'Selatan'), [4, 5]);
});

test('wilayah yang hilang tidak dicentang dari awal', () => {
	const b = (kunci: string, jenis: BedaWilayah['jenis']): BedaWilayah => ({
		kunci,
		jenis,
		level: 'desa',
		kode: '9901032001',
		nama: 'Purwa',
		kode_lama: '9901022001',
		nama_lama: 'Purwa Lama',
		punya_data: false
	});
	assert.deepEqual(pilihanAwal([b('a', 'nama'), b('b', 'hilang'), b('c', 'kode')]), ['a', 'c']);
	assert.equal(keteranganBeda(b('a', 'kode')), 'Purwa: 99.01.02.2001 menjadi 99.01.03.2001');
	assert.equal(keteranganBeda(b('a', 'nama')), 'Purwa Lama menjadi Purwa');
});

test('kop dan kegiatan baru mengikuti daerah dan instansi', () => {
	const p = { nama_lengkap: 'Kota Uji', instansi: 'Dinas Contoh', singkatan: 'DC' };
	assert.equal(kopBawaan(p).baris1, 'PEMERINTAH KOTA UJI');
	assert.equal(kopBawaan(p).penerbit, 'DC Kota Uji');
	assert.equal(kegiatanBaru(p).organizer, 'Dinas Contoh Kota Uji');
	assert.equal(kegiatanBaru(p).coverage_area, 'Kota Uji');
});
