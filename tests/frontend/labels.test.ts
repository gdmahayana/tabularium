// SPDX-License-Identifier: AGPL-3.0-only
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { label, adalahStatusNilaiKosong } from '../../src/lib/labels.ts';
import { formatAngka, formatWaktu } from '../../src/lib/format.ts';

test('kode terdaftar diterjemahkan', () => {
	assert.equal(label('status_dataset', 'draft'), 'Draf');
	assert.equal(label('tipe_periode', 'tanpa_periode'), 'Tanpa periode');
	assert.equal(label('aksi_audit', 'update'), 'Diubah');
	assert.equal(label('tipe_data', 'integer'), 'Bilangan bulat');
});

test('kode tak dikenal dan kosong tidak hilang', () => {
	assert.equal(label('status_dataset', 'baru'), 'baru');
	assert.equal(label('status_dataset', null), '—');
	assert.equal(label('status_dataset', ''), '—');
});

test('status nilai kosong dikenali, terisi dan teks biasa tidak', () => {
	assert.equal(adalahStatusNilaiKosong('kosong'), true);
	assert.equal(adalahStatusNilaiKosong('tidak_berlaku'), true);
	assert.equal(adalahStatusNilaiKosong('terisi'), false);
	assert.equal(adalahStatusNilaiKosong('Desa Contoh'), false);
	assert.equal(adalahStatusNilaiKosong(0), false);
});

test('angka gaya Indonesia, nol tetap nol', () => {
	assert.equal(formatAngka(1234.5), '1.234,5');
	assert.equal(formatAngka(0), '0');
	assert.equal(formatAngka(null), '—');
	assert.equal(formatAngka('teks'), 'teks');
});

test('waktu ISO dibaca, string rusak dikembalikan', () => {
	assert.match(formatWaktu('2026-12-17T03:00:00.000Z'), /2026/);
	assert.equal(formatWaktu('bukan tanggal'), 'bukan tanggal');
	assert.equal(formatWaktu(null), '—');
});

test('status siklus baru punya label', () => {
	assert.equal(label('status_dataset', 'disetujui'), 'Disetujui Walidata Pendukung');
	assert.equal(label('status_dataset', 'dikembalikan'), 'Dikembalikan');
});
