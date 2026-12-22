// SPDX-License-Identifier: AGPL-3.0-only
// Data sintetis saja (AGENTS.md aturan 7).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { DaftarAcuan, Kolom } from '../../src/lib/api.ts';
import {
	bisaPengenal,
	kodeTipe,
	miripPengenal,
	mengenaliOrang,
	namaRekap,
	pisahSatuan,
	tampilTeks,
	periksaTujuan,
	sebaiknyaTidakDisimpan,
	pilihanTipe,
	tampilSel,
	uraiTipe,
	usulkanTujuan
} from '../../src/lib/format-baris.ts';

const kolom = (id: number, name: string, role: Kolom['role'] = null): Kolom => ({
	id,
	code: name.toLowerCase(),
	name,
	definition: null,
	data_type: role === 'group' ? 'list' : 'text',
	unit: null,
	list_id: role === 'group' ? 5 : null,
	list_level: role === 'group' ? 'item' : null,
	list_name: null,
	role,
	is_required: false,
	is_personal: false
});

test('tipe kolom daftar acuan memuat daftar dan tingkatnya', () => {
	const daftar = [
		{ id: 1, name: 'Wilayah Uji', kind: 'wilayah', jumlah: 3 },
		{ id: 5, name: 'OPD', kind: 'umum', jumlah: 2 },
		{ id: 6, name: 'Kosong', kind: 'umum', jumlah: 0 }
	] as DaftarAcuan[];
	assert.deepEqual(
		pilihanTipe(daftar)
			.map((t) => t.nilai)
			.slice(5),
		['list:1:desa', 'list:1:kecamatan', 'list:5:item']
	);
	const t = uraiTipe('list:5:item');
	assert.deepEqual(t, { data_type: 'list', list_id: 5, list_level: 'item' });
	assert.equal(kodeTipe(kolom(1, 'OPD', 'group')), 'list:5:item');
	assert.deepEqual(uraiTipe('text'), { data_type: 'text', list_id: null, list_level: null });
});

test('impor pertama membuat kolom, sesudahnya hanya yang dikenal', () => {
	const berkas = ['no', 'register', 'opd', 'nik_pemegang'];
	const judul = { no: 'No.', register: 'Register', opd: 'OPD', nik_pemegang: 'NIK Pemegang' };
	const ke = (k: Kolom[]) => usulkanTujuan(berkas, judul, [], k).map((t) => t.ke);
	assert.deepEqual(ke([kolom(7, 'OPD', 'group')]), ['abaikan', 'baru', '7', 'abaikan']);
	assert.deepEqual(ke([kolom(7, 'OPD', 'group'), kolom(8, 'Register', 'key')]), [
		'abaikan',
		'8',
		'7',
		'abaikan'
	]);
	const pemilik = usulkanTujuan(
		['opd_pemilik'],
		{ opd_pemilik: 'OPD Pemilik' },
		[],
		[kolom(7, 'OPD', 'group')]
	);
	assert.equal(pemilik[0].ke, '7');
});

test('kolom rincian dan pengenal wajib dipasangkan, dan tidak boleh dobel', () => {
	const k = [kolom(7, 'OPD', 'group'), kolom(8, 'Register', 'key')];
	const t = (ke: string[]) =>
		ke.map((x, i) => ({
			kolom: `k${i}`,
			judul: '',
			ke: x,
			nama: '',
			tipe: 'text',
			pribadi: false
		}));
	assert.match(periksaTujuan(t(['abaikan']), k)!, /minimal satu/);
	assert.match(periksaTujuan(t(['8']), k)!, /berisi OPD/);
	assert.match(periksaTujuan(t(['7', 'baru']), k)!, /pengenal/);
	assert.match(periksaTujuan(t(['7', '8', '8']), k)!, /Register dipilih/);
	assert.equal(periksaTujuan(t(['7', '8', 'baru']), k), null);
});

test('pengenal harus terisi dan tidak kembar dalam satu periode', () => {
	const b = [
		{ r: 'A1', t: 2024 },
		{ r: 'a1', t: 2025 }
	];
	assert.equal(bisaPengenal(b, 'r'), false);
	assert.equal(bisaPengenal(b, 'r', 't'), true);
	assert.equal(bisaPengenal([{ r: 'A1' }, { r: null }], 'r'), false);
	assert.ok(miripPengenal('Nomor Register') && miripPengenal('Kode Barang'));
	assert.ok(!miripPengenal('Nama Barang'));
});

test('judul data pribadi dikenali', () => {
	for (const j of ['NIK', 'no_hp', 'Nomor Rekening', 'Tanggal Lahir'])
		assert.ok(sebaiknyaTidakDisimpan(j) && mengenaliOrang(j), j);
	for (const j of ['Teknik', 'Nilai', 'No Register', 'Tanggal Perolehan', 'Alamat', 'Nama Barang'])
		assert.ok(!sebaiknyaTidakDisimpan(j) && !mengenaliOrang(j, ['Register']), j);
	assert.ok(sebaiknyaTidakDisimpan('Alamat', ['NIP', 'Alamat']));
	assert.ok(mengenaliOrang('Nama Pegawai') && mengenaliOrang('nip'));
	assert.ok(mengenaliOrang('Nama', ['NIP', 'Nama']) && !mengenaliOrang('Nama', ['Register']));
});

test('berkas pegawai mengusulkan tanda pribadi dan melewatkan yang tidak perlu', () => {
	const berkas = ['nip', 'nama', 'golongan', 'alamat', 'gaji'];
	const t = usulkanTujuan(berkas, {}, ['integer', 'text', 'text', 'text', 'integer'], []);
	assert.deepEqual(
		t.map((x) => [x.ke, x.pribadi]),
		[
			['baru', true],
			['baru', true],
			['baru', false],
			['abaikan', true],
			['abaikan', true]
		]
	);
	assert.equal(t[0].tipe, 'text');
	assert.ok(miripPengenal('NIP'));
});

test('tahun tidak diberi pemisah ribuan dan kosong bukan nol', () => {
	assert.equal(tampilSel({ data_type: 'integer', name: 'Tahun perolehan' }, 2019), '2019');
	assert.equal(tampilSel({ data_type: 'integer', name: 'Nilai' }, 2019), '2.019');
	assert.equal(tampilSel({ data_type: 'integer', name: 'Nilai' }, null), '—');
	assert.equal(
		namaRekap('Jumlah barang', { kolom: 'Kondisi', isi: 'Rusak berat' }),
		'Jumlah barang, kondisi Rusak berat'
	);
});

test('satuan di judul kolom angka dipisahkan', () => {
	assert.deepEqual(pisahSatuan('Nilai Perolehan (Rp)', 'integer'), {
		name: 'Nilai Perolehan',
		unit: 'Rp'
	});
	assert.deepEqual(pisahSatuan('Merek (jika ada)', 'text'), {
		name: 'Merek (jika ada)',
		unit: null
	});
	assert.equal(tampilTeks({ data_type: 'decimal', name: 'Nilai' }, '1500000'), '1.500.000');
	assert.equal(tampilTeks({ data_type: 'text', name: 'Kode' }, '0150'), '0150');
	assert.equal(tampilTeks(undefined, null), 'kosong');
});
