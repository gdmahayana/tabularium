// SPDX-License-Identifier: AGPL-3.0-only
// Data sintetis saja (AGENTS.md aturan 7).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { BarisKelola, BedaAcuan, DaftarAcuan } from '../../src/lib/api.ts';
import {
	acuanBerisi,
	keteranganBeda,
	pilihanAwal,
	pilihanTujuan,
	ringkasAcuan,
	saringBaris,
	tampilKode
} from '../../src/lib/format-acuan.ts';

const w = (id: number, ubah: Partial<BarisKelola>): BarisKelola => ({
	id,
	kode: null,
	nama: `Baris ${id}`,
	jenis: 'item',
	kecamatan: null,
	hubungan_id: null,
	hubungan: null,
	valid_to: null,
	...ubah
});
const beda = (ubah: Partial<BedaAcuan>): BedaAcuan => ({
	kunci: 'id:1',
	jenis: 'ubah',
	level: 'item',
	kode: '02',
	nama: 'Dinas Baru',
	hubungan: null,
	kode_lama: null,
	nama_lama: 'Dinas Lama',
	hubungan_lama: null,
	punya_data: true,
	...ubah
});
const l = (id: number, ubah: Partial<DaftarAcuan>): DaftarAcuan => ({
	id,
	name: `Daftar ${id}`,
	kind: 'umum',
	jumlah: 3,
	kecamatan: 0,
	link_list_id: null,
	link_level: null,
	belum_terhubung: 0,
	dataset: 0,
	...ubah
});

test('kode bertitik hanya untuk wilayah', () => {
	assert.equal(tampilKode('9901012001', true), '99.01.01.2001');
	assert.equal(tampilKode('9901012001', false), '9901012001');
	assert.equal(tampilKode(null, true), '');
});

test('perbedaan hanya menyebut yang berubah', () => {
	assert.equal(keteranganBeda(beda({}), false), 'Dinas Lama: nama menjadi Dinas Baru, kode 02');
	assert.equal(
		keteranganBeda(beda({ nama: 'Dinas Lama', kode: null, hubungan: 'Utara' }), false),
		'Dinas Lama: terhubung ke Utara'
	);
	assert.equal(keteranganBeda(beda({ jenis: 'baru' }), false), 'Dinas Baru (02)');
	assert.deepEqual(pilihanAwal([beda({}), beda({ jenis: 'hilang', kunci: 'id:2' })]), ['id:1']);
});

test('kecamatan tampil bila desanya cocok', () => {
	const isi = [
		w(1, { nama: 'Utara', jenis: 'kecamatan', kecamatan: 'Utara', kode: '990101' }),
		w(2, { nama: 'Sukamaju', jenis: 'desa', kecamatan: 'Utara', kode: '9901012001' }),
		w(3, { nama: 'Selatan', jenis: 'kecamatan', kecamatan: 'Selatan', kode: '990102' }),
		w(4, { nama: 'Lama', jenis: 'desa', kecamatan: 'Selatan', valid_to: '2026-01-01' })
	];
	const id = (c: string, n = false) => saringBaris(isi, c, n).map((x) => x.id);
	assert.deepEqual(id('suka'), [1, 2]);
	assert.deepEqual(id('99.01.01'), [1, 2]);
	assert.deepEqual(id(''), [1, 2, 3]);
	assert.deepEqual(id('lama', true), [3, 4]);
	assert.deepEqual(
		saringBaris([w(1, { hubungan_id: 9, hubungan: 'Utara' }), w(2, {})], '', false, true).map(
			(x) => x.id
		),
		[2]
	);
});

test('tujuan hubungan tidak berantai', () => {
	const semua = [
		l(0, { kind: 'tunggal' }),
		l(1, { kind: 'wilayah' }),
		l(2, {}),
		l(3, { link_list_id: 1, link_level: 'kecamatan' }),
		l(4, {})
	];
	assert.deepEqual(
		pilihanTujuan(semua, 2).map((p) => p.nilai),
		['1:kecamatan', '1:desa', '4:item']
	);
	semua.push(l(5, { link_list_id: 2, link_level: 'item' }));
	assert.deepEqual(pilihanTujuan(semua, 2), []);
});

test('katalog menampilkan daftar yang berisi beserta pemakaiannya', () => {
	const semua = [
		{ id: 0, name: 'Tanpa acuan', kind: 'tunggal', jumlah: 1, kecamatan: 0, dataset: 1 },
		{ id: 1, name: 'Wilayah', kind: 'wilayah', jumlah: 0, kecamatan: 0, dataset: 0 },
		{ id: 2, name: 'Wilayah Uji', kind: 'wilayah', jumlah: 5, kecamatan: 2, dataset: 3 },
		{ id: 3, name: 'OPD', kind: 'umum', jumlah: 4, kecamatan: 0, dataset: 0 }
	] as DaftarAcuan[];
	assert.deepEqual(acuanBerisi(semua).map(ringkasAcuan), [
		'2 kecamatan, 5 desa atau kelurahan, dipakai 3 dataset',
		'4 baris, belum dipakai dataset'
	]);
});
