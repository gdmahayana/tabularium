// SPDX-License-Identifier: AGPL-3.0-only
// Data sintetis saja (AGENTS.md aturan 7).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
	aliasBaru,
	barisSumber,
	kenaliCara,
	keSumber,
	peringatanDampak,
	periksaSumber,
	pilihHitungan,
	pilihVariabel,
	sumberDari,
	sumberUntukCara,
	susunRumus,
	uraianHitungan
} from '../../src/lib/format-indikator.ts';

const desa = {
	list_id: 1,
	list_name: 'Wilayah',
	unit_kind: 'desa',
	label: 'Desa saja',
	jumlah: 3
};

test('membuka lalu menyimpan indikator tidak mengubah sumbernya', () => {
	const ind = {
		variables: [
			{ variable_id: 7, alias: 'a', aggregate: 'sum', filter_text: null, period_offset: 0 },
			{
				variable_id: 9,
				alias: 'b',
				aggregate: 'count_text',
				filter_text: 'Maju',
				period_offset: -1
			}
		],
		unit_counts: [{ alias: 'd', list_id: 1, unit_kind: 'desa' }]
	};
	const baris = barisSumber(ind, (id) => (id === 7 ? 1 : 2));
	assert.deepEqual(
		baris.map((b) => [b.jenis, b.asal_id]),
		[
			['dataset', 1],
			['dataset', 2],
			['acuan', 1]
		]
	);
	assert.deepEqual(keSumber(baris), ind);
});

test('alias diusulkan, tidak bentrok, dan alias ketikan sendiri dipertahankan', () => {
	const a = pilihVariabel(sumberDari('dataset:1'), { id: 3, code: 'kader' }, []);
	const b = pilihVariabel(sumberDari('dataset:2'), { id: 8, code: 'kader' }, [a]);
	assert.deepEqual([a.alias, b.alias], ['kader', 'kader_2']);
	const sendiri = { ...a, alias: 'x', alias_otomatis: false };
	assert.equal(pilihVariabel(sendiri, { id: 4, code: 'lain' }, []).alias, 'x');
	assert.equal(pilihHitungan(sumberDari('acuan:1'), desa, []).alias, 'jumlah_desa');
	assert.equal(aliasBaru('2025 Jumlah KK!', []), 'n_2025_jumlah_kk');
});

test('sumber yang belum lengkap tidak bisa disimpan', () => {
	const hitung = pilihHitungan(sumberDari('acuan:1'), desa, []);
	const variabel = pilihVariabel(sumberDari('dataset:1'), { id: 3, code: 'kader' }, []);
	assert.match(periksaSumber([sumberDari('dataset:1')]) ?? '', /Pilih variabel/);
	assert.match(periksaSumber([{ ...variabel, alias: ' ' }]) ?? '', /Isi nama pendek/);
	assert.match(periksaSumber([hitung]) ?? '', /minimal satu variabel/);
	assert.equal(periksaSumber([variabel, hitung]), null);
});

test('uraian menyebut apa yang dihitung', () => {
	assert.equal(
		uraianHitungan({ alias: 'n', list_id: 1, unit_kind: 'desa' }, [desa]),
		'n = banyaknya baris “Desa saja” di daftar acuan Wilayah'
	);
});

test('peringatan dampak menyebut hasil yang hilang dan data yang sudah disetujui', () => {
	const p = (period: string, baru: number | null, status: string | null) => ({
		period,
		lama: 10,
		baru,
		berubah: 1,
		status
	});
	assert.deepEqual(peringatanDampak([p('2026', 12, 'draf')]), []);
	const t = peringatanDampak([p('2024', null, 'diserahkan'), p('2025', 12, 'disetujui')]);
	assert.equal(t.length, 2);
	assert.match(t[0], /^Hasil 2024 menjadi kosong/);
	assert.match(t[1], /^Data 2024, 2025 sudah disetujui/);
});

const angka = (alias: string, variable_id: number, aggregate = 'sum') => ({
	...sumberDari('dataset:1'),
	alias,
	variable_id,
	aggregate
});

test('rumus tersimpan dikenali dan disimpan lagi tanpa berubah', () => {
	// Rust mengurutkan sumber menurut alias, jadi pembagi bisa datang lebih dulu.
	const kasus = [
		{
			rumus: 'ratio(kelompok,binaan)*100',
			sumber: [angka('binaan', 1), angka('kelompok', 2)],
			cara: 'persentase'
		},
		{
			rumus: 'n / total * 100',
			sumber: [angka('n', 1, 'count_text'), angka('total', 1, 'count')],
			cara: 'persentase'
		},
		{ rumus: 'warga', sumber: [angka('warga', 1)], cara: 'jumlah' },
		{ rumus: 'ratio(s, n)', sumber: [angka('n', 1, 'count'), angka('s', 1)], cara: 'rata' },
		{ rumus: 'ratio(a, b)', sumber: [angka('a', 1), angka('b', 2)], cara: 'rumus' },
		{ rumus: 'a - b', sumber: [angka('a', 1), angka('b', 2)], cara: 'rumus' }
	];
	for (const k of kasus) {
		const kenal = kenaliCara(k.rumus, k.sumber);
		assert.equal(kenal.cara, k.cara, k.rumus);
		const simpan = susunRumus(kenal.cara, kenal.sumber, k.rumus);
		assert.equal(simpan.formula, k.rumus);
		const urut = (s: { alias: string }[]) => [...s].sort((a, b) => a.alias.localeCompare(b.alias));
		assert.deepEqual(urut(simpan.sumber), k.sumber);
	}
});

test('rata-rata membagi jumlah dengan banyaknya baris variabel yang sama', () => {
	const { formula, sumber } = susunRumus('rata', [angka('skor', 5)], '');
	assert.equal(formula, 'ratio(skor, banyak_skor)');
	assert.deepEqual(
		sumber.map((s) => [s.alias, s.variable_id, s.aggregate]),
		[
			['skor', 5, 'sum'],
			['banyak_skor', 5, 'count']
		]
	);
});

test('mengganti cara hitung mempertahankan variabel yang sudah dipilih', () => {
	const kosong = sumberDari('dataset:9');
	const dua = sumberUntukCara('persentase', [angka('a', 1)], kosong);
	assert.deepEqual(
		dua.map((s) => [s.asal_id, s.variable_id]),
		[
			[1, 1],
			[1, 0]
		]
	);
	assert.deepEqual(sumberUntukCara('jumlah', dua, kosong), [dua[0]]);
	assert.equal(sumberUntukCara('jumlah', [sumberDari('acuan:1')], kosong)[0].jenis, 'dataset');
});
