// SPDX-License-Identifier: AGPL-3.0-only
// Data sintetis saja (AGENTS.md aturan 7).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
	formatNilai,
	teksPerubahan,
	judulWidget,
	csvWidget,
	htmlWidget,
	lembarWidget,
	namaBerkas,
	kelompokWidget,
	widgetStandar,
	widgetDataset
} from '../../src/lib/format-dasbor.ts';
import { langkahDari, bolehPublikasi } from '../../src/lib/status.ts';
import type { DataWidget } from '../../src/lib/api.ts';

const persen = { measure: 'persentase', unit: 'persen' };
const jumlah = { measure: 'jumlah', unit: 'desa' };

function widget(kind: DataWidget['widget']['kind']): DataWidget {
	return {
		widget: { id: 1, kind, title: null, indicator_ids: [9], size: 'sedang', sort_order: 1 },
		indikator: [
			{
				id: 9,
				code: 'uji',
				name: 'Persentase Uji',
				unit: 'persen',
				measure: 'persentase',
				rpjmd: true,
				is_public: true
			}
		],
		total: { region_id: 1, name: 'Kabupaten Contoh', nilai: [50] },
		rincian_label: 'kecamatan',
		periode_sebelumnya: '2025',
		sebelumnya: { region_id: 1, name: 'Contoh', nilai: [25] },
		rincian: [
			{ region_id: 2, name: 'Kec "A"', nilai: [100] },
			{ region_id: 3, name: 'Kec B', nilai: [null] }
		],
		tren: [
			[
				{ period: '2025', nilai: 25 },
				{ period: '2026', nilai: 50 }
			]
		],
		status: 'disetujui',
		boleh_publikasi: true,
		dibatasi: false,
		dataset_ids: [1],
		sumber: ['Sumber <uji>'],
		diimpor_pada: null,
		usang: false,
		belum_dihitung: false,
		temuan: []
	};
}

test('nilai diformat gaya Indonesia menurut ukuran', () => {
	assert.equal(formatNilai(74.6667, persen), '74,7%');
	assert.equal(formatNilai(81.18, { measure: 'rata_rata', unit: 'skor' }), '81,18');
	assert.equal(formatNilai(56, jumlah), '56 desa');
	assert.equal(formatNilai(1234, jumlah, false), '1.234');
	assert.equal(formatNilai(null, persen), '—');
	assert.equal(formatNilai(82, { measure: null, unit: 'orang' }), '82 orang');
	assert.equal(formatNilai(1250.5, { measure: null, unit: null }), '1.250,5');
});

test('perubahan menyebut arah, besar, dan nilai lalu', () => {
	assert.equal(teksPerubahan(74.7, 32, '2025', persen), 'naik 42,7 poin dari 2025 (32,0%)');
	assert.equal(teksPerubahan(10, 12, '2025', jumlah), 'turun 2 dari 2025 (12 desa)');
	assert.equal(teksPerubahan(5, null, '2025', jumlah), null);
});

test('judul bawaan dibentuk dari indikator dan bentuk', () => {
	assert.equal(judulWidget(widget('batang'), '2026'), 'Persentase Uji per kecamatan, 2026');
	assert.equal(judulWidget(widget('tren'), '2026'), 'Tren Persentase Uji');
	const w = widget('kartu');
	w.widget.title = 'Judul sendiri';
	assert.equal(judulWidget(w, '2026'), 'Judul sendiri');
});

test('daftar lain memakai namanya sendiri, dan data tanpa acuan tidak punya rincian', () => {
	const opd = { ...widget('batang'), rincian_label: 'OPD' };
	assert.equal(judulWidget(opd, '2026'), 'Persentase Uji per OPD, 2026');
	assert.match(csvWidget({ ...widget('tabel'), rincian_label: 'OPD' }, '2026'), /\r\nOPD;/);
	const tunggal = { ...widget('tabel'), rincian_label: null, rincian: [] };
	assert.equal(judulWidget(tunggal, '2026'), 'Ringkasan, 2026');
	assert.deepEqual(
		widgetStandar([{ id: 1, unit: 'orang' }], false).map((w) => w.kind),
		['kartu', 'tren']
	);
});

test('CSV: titik koma, kutip dilindungi, kosong tetap kosong, baris kabupaten di akhir', () => {
	const csv = csvWidget(widget('tabel'), '2026').split('\r\n');
	assert.equal(csv[2], 'Wilayah;Persentase Uji (persen)');
	assert.equal(csv[3], '"Kec ""A""";100');
	assert.equal(csv[4], 'Kec B;');
	assert.equal(csv[5], 'Kabupaten Contoh;50');
	const tren = csvWidget(widget('tren'), '2026').split('\r\n');
	assert.equal(tren[2], 'Periode;Persentase Uji (persen)');
	assert.equal(tren[4], '2026;50');
});

test('HTML siap tempel tidak membawa tag dari data', () => {
	const html = htmlWidget(widget('tabel'), '2026');
	assert.ok(html.includes('Sumber &lt;uji&gt;'));
	assert.ok(html.includes('Kec &quot;A&quot;'));
	assert.ok(!html.includes('<script'));
	assert.ok(html.includes('>100,0%<'));
});

test('lembar Excel menyimpan angka sebagai angka', () => {
	const l = lembarWidget(widget('tabel'), '2026', 1);
	assert.deepEqual(l.rows[0], ['Kec "A"', 100]);
	assert.deepEqual(l.rows[1], ['Kec B', null]);
	assert.ok(l.name.length <= 31);
});

test('nama berkas aman', () => {
	assert.equal(namaBerkas('Status Desa: Karangasem 2026!'), 'status-desa-karangasem-2026');
	assert.equal(namaBerkas('***'), 'berkas');
});

test('langkah status dan gerbang publikasi', () => {
	assert.deepEqual(
		langkahDari('draf').map((l) => l.ke),
		['diperiksa']
	);
	assert.deepEqual(
		langkahDari('diperiksa').map((l) => l.ke),
		['disetujui', 'draf']
	);
	assert.ok(langkahDari('disetujui')[0]?.isian.includes('bukti'));
	assert.equal(bolehPublikasi('draf'), false);
	assert.equal(bolehPublikasi('diperiksa'), false);
	assert.equal(bolehPublikasi('disetujui'), true);
	assert.equal(bolehPublikasi(null), false);
});

test('selisih diberi tanda', () => {
	assert.equal(formatNilai(3.07, { measure: 'selisih', unit: 'poin' }), '+3,07 poin');
	assert.equal(formatNilai(-1.5, { measure: 'selisih', unit: 'poin' }, false), '−1,50');
});

test('widget dikelompokkan per dataset menurut urutan widget', () => {
	const a = { ...widget('kartu'), dataset_ids: [2] };
	const b = { ...widget('batang'), dataset_ids: [1] };
	const c = { ...widget('tren'), dataset_ids: [2] };
	const ds = [
		{ dataset_id: 1, name: 'Satu', status: 'draf', sumber: null, diimpor_pada: null, temuan: [] },
		{ dataset_id: 2, name: 'Dua', status: null, sumber: null, diimpor_pada: null, temuan: [] }
	];
	const g = kelompokWidget([a, b, c], ds);
	assert.deepEqual(
		g.map((k) => [k.nama, k.widgets.length]),
		[
			['Dua', 2],
			['Satu', 1]
		]
	);
});

test('widget standar seragam: persen jadi indikator utama', () => {
	const w = widgetStandar([
		{ id: 1, unit: 'desa' },
		{ id: 2, unit: 'persen' },
		{ id: 3, unit: 'desa', archived_at: '2026-01-01' }
	]);
	assert.deepEqual(
		w.map((x) => [x.kind, x.indicator_ids]),
		[
			['kartu', [2]],
			['kartu', [1]],
			['batang', [2]],
			['tren', [2]],
			['tabel', [2, 1]]
		]
	);
	assert.deepEqual(widgetStandar([]), []);
});

test('widget lintas dataset tampil di setiap dataset yang dipakainya', () => {
	const a = { ...widget('kartu'), dataset_ids: [1] };
	const b = { ...widget('tabel'), dataset_ids: [1, 2] };
	assert.equal(widgetDataset([a, b], 2).length, 1);
	assert.equal(widgetDataset([a, b], 1).length, 2);
	assert.equal(widgetDataset([a, b], null).length, 0);
});
