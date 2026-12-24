<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Mengetik nilai baru tanpa berkas. Nilai yang sudah tersimpan hanya ditampilkan; mengubahnya
     lewat Kualitas Data supaya ada alasannya. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import {
		api,
		type Dataset,
		type ItemPerbaikan,
		type BarisTabel,
		type TabelPerbaikan,
		type VariabelTabel
	} from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import { bacaIsian, tampilNilai, tautanKualitas } from '#lib/format-kualitas';
	import { contohPeriode, periksaPeriode } from '#lib/periode';
	import { jagaIsian, tanyaDulu } from '#lib/belum-simpan.svelte';
	import { enterPindah } from '#lib/pindah-sel';
	import { pesanTempel, sebarkan, selTempelan } from '#lib/tempel';

	let datasets = $state<Dataset[]>([]);
	let datasetId = $state(0);
	let periode = $state('');
	/** Periode yang tabelnya sedang tampil. */
	let dibuka = $state('');
	let tabel = $state<TabelPerbaikan | null>(null);
	let isian = $state<Record<string, string>>({});
	let galat = $state('');
	let pesan = $state('');
	let proses = $state(false);
	let kabarTempel = $state('');
	jagaIsian(() => tabel !== null && Object.values(isian).some((t) => t.trim() !== ''));

	const ds = $derived(datasets.find((d) => d.id === datasetId));
	const tunggal = $derived(ds?.list_kind === 'tunggal');
	const kunci = (b: BarisTabel, v: VariabelTabel) => `${b.unit_id}:${v.id}`;

	onMount(async () => {
		try {
			datasets = await api.dataset.daftar();
		} catch (e) {
			galat = String(e);
		}
	});

	async function buka() {
		galat = '';
		pesan = '';
		if (ds?.row_kind === 'bebas') return;
		const salah = ds ? periksaPeriode(ds.period_type, periode) : 'Pilih dataset dulu.';
		if (salah) {
			galat = salah;
			return;
		}
		isian = {};
		kabarTempel = '';
		try {
			tabel = await api.perbaikan.tabel(datasetId, periode.trim());
			dibuka = periode.trim();
		} catch (e) {
			galat = String(e);
		}
	}

	const olahan = $derived.by(() => {
		const items: ItemPerbaikan[] = [];
		const salah: Record<string, string> = {};
		for (const b of tabel?.baris ?? [])
			for (const v of tabel?.variabel ?? []) {
				const teks = isian[kunci(b, v)] ?? '';
				// Sel yang dibiarkan kosong belum diisi, bukan nol dan bukan "Kosong".
				if (teks.trim() === '') continue;
				const nilai = bacaIsian(teks, v.data_type);
				if ('galat' in nilai) salah[kunci(b, v)] = nilai.galat;
				else items.push({ variable_id: v.id, unit_id: b.unit_id, ...nilai });
			}
		return { items, salah };
	});
	const jumlahSalah = $derived(Object.keys(olahan.salah).length);

	function gantiDataset(e: Event & { currentTarget: HTMLSelectElement }) {
		const id = Number(e.currentTarget.value);
		// Tampilan pilihan dikembalikan dulu; berganti hanya bila operator setuju.
		e.currentTarget.value = String(datasetId);
		tanyaDulu(() => {
			datasetId = id;
			pesan = '';
			tabel = null;
			isian = {};
			kabarTempel = '';
		});
	}

	/** Tempelan beberapa sel dari Excel disebar ke kanan dan ke bawah. */
	function tempel(e: ClipboardEvent, b: BarisTabel, v: VariabelTabel) {
		const sel = selTempelan(e.clipboardData?.getData('text/plain') ?? '');
		if (!sel) return;
		e.preventDefault();
		const variabel = tabel?.variabel ?? [];
		const baris = tabel?.baris ?? [];
		// Dataset satu nilai ditampilkan menurun: satu kolom Excel mengisi variabel berurutan.
		const susunan = tunggal && sel.every((s) => s.length === 1) ? [sel.map((s) => s[0])] : sel;
		const h = sebarkan(
			susunan,
			{ baris: baris.indexOf(b), kolom: variabel.indexOf(v) },
			{ baris: baris.length, kolom: variabel.length },
			(r, k, teks) => {
				// Nilai yang sudah tersimpan hanya diubah lewat Kualitas Data.
				if (baris[r].nilai[variabel[k].id]) return false;
				isian[kunci(baris[r], variabel[k])] = teks;
				return true;
			}
		);
		kabarTempel = pesanTempel(h);
	}

	async function simpan() {
		proses = true;
		galat = '';
		try {
			const n = await api.isiLangsung(datasetId, dibuka, olahan.items);
			await buka();
			pesan = `${n} nilai tersimpan.`;
		} catch (e) {
			galat = String(e);
		} finally {
			proses = false;
		}
	}
</script>

{#snippet isi(b: BarisTabel, v: VariabelTabel)}
	{@const kk = kunci(b, v)}
	{#if b.nilai[v.id]}
		<span style="color:var(--muted)" title="Sudah tersimpan. Ubah lewat Kualitas Data."
			>{tampilNilai(b.nilai[v.id].status, b.nilai[v.id].nilai)}</span
		>
	{:else}
		<input
			value={isian[kk] ?? ''}
			oninput={(e) => (isian[kk] = e.currentTarget.value)}
			onpaste={(e) => tempel(e, b, v)}
			onkeydown={enterPindah}
			aria-label="{v.name}, {b.unit_name}"
			aria-invalid={olahan.salah[kk] ? 'true' : undefined}
			placeholder={v.data_type === 'date' ? 'TTTT-BB-HH' : ''}
			class="w-full rounded border px-2 py-1 {olahan.salah[kk] ? 'border-red-500 bg-red-50' : ''}"
			style={olahan.salah[kk] ? '' : 'border-color:var(--border)'}
		/>
		{#if olahan.salah[kk]}<span class="text-xs text-red-700">{olahan.salah[kk]}</span>{/if}
	{/if}
{/snippet}

<form
	class="flex flex-wrap items-end gap-3 mb-4 text-sm"
	onsubmit={(e) => {
		e.preventDefault();
		tanyaDulu(buka);
	}}
>
	<label
		>Dataset
		<select
			value={datasetId}
			onchange={gantiDataset}
			class="mt-1 block border rounded px-2 py-1.5 bg-white"
			style="border-color:var(--border)"
		>
			<option value={0}>Pilih dataset</option>
			{#each datasets as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
		</select>
	</label>
	{#if ds?.period_type !== 'tanpa_periode' && ds?.row_kind !== 'bebas'}
		<label
			>Periode
			<input
				bind:value={periode}
				placeholder={contohPeriode(ds?.period_type ?? 'tahunan')}
				class="mt-1 block border rounded px-2 py-1.5 w-32"
				style="border-color:var(--border)"
			/>
		</label>
	{/if}
	{#if ds?.row_kind === 'bebas'}
		<a
			href="/katalog/{ds.id}?tab=data"
			class="px-3 py-1.5 rounded border bg-white"
			style="border-color:var(--border)">Tambah baris di Katalog</a
		>
	{:else}
		<Button type="submit">Buka isian</Button>
	{/if}
</form>

{#if galat}<p class="text-sm text-red-700 mb-3" role="alert">{galat}</p>{/if}
{#if pesan}
	<p class="text-sm text-green-700 mb-3" role="status">
		{pesan}
		<a href={tautanKualitas(datasetId, dibuka)} class="underline">Periksa kualitas data</a>
	</p>
{/if}

{#if tabel}
	{#if tabel.variabel.length === 0}
		<p class="text-sm" style="color:var(--muted)">
			Dataset ini belum punya variabel. Tambahkan dulu di <a
				href="/katalog/{datasetId}"
				class="underline">Katalog</a
			>.
		</p>
	{:else if tunggal && tabel.baris[0]}
		<div class="grid gap-3 max-w-md text-sm">
			{#each tabel.variabel as v (v.id)}
				<div>
					<div class="mb-1">
						{v.name}{#if v.unit}{' '}<span style="color:var(--muted)"> ({v.unit})</span>{/if}
					</div>
					{@render isi(tabel.baris[0], v)}
				</div>
			{/each}
		</div>
	{:else}
		<div
			class="border rounded-lg overflow-auto max-h-[60vh] bg-white"
			style="border-color:var(--border)"
		>
			<table class="text-sm w-full border-separate border-spacing-0">
				<thead>
					<tr>
						<th
							scope="col"
							class="sticky top-0 left-0 z-20 text-left px-3 py-2 font-medium border-b"
							style="background:var(--bg)">{ds?.list_kind === 'umum' ? ds.list_name : 'Wilayah'}</th
						>
						{#each tabel.variabel as v (v.id)}
							<th
								scope="col"
								class="sticky top-0 z-10 text-left px-3 py-2 font-medium min-w-32 align-bottom border-b"
								style="background:var(--bg)"
								>{v.name}{#if v.unit}{' '}<span class="font-normal" style="color:var(--muted)">
										({v.unit})</span
									>{/if}</th
							>
						{/each}
					</tr>
				</thead>
				<tbody>
					{#each tabel.baris as b (b.unit_id)}
						<tr>
							<th
								scope="row"
								class="sticky left-0 z-10 bg-white text-left px-3 py-1 font-normal whitespace-nowrap border-b"
								>{b.unit_name}{#if b.unit_level === 'desa' && b.induk}<span
										class="text-xs"
										style="color:var(--muted)">, {b.induk}</span
									>{/if}</th
							>
							{#each tabel.variabel as v (v.id)}<td class="px-2 py-1 border-b"
									>{@render isi(b, v)}</td
								>{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
	{#if tabel.variabel.length > 0}
		{#if kabarTempel}<p class="text-sm mt-3" role="status">{kabarTempel}</p>{/if}
		<div class="flex flex-wrap items-center gap-3 mt-3 text-sm">
			<Button
				varian="utama"
				disabled={proses || olahan.items.length === 0 || jumlahSalah > 0}
				onclick={simpan}>{proses ? 'Menyimpan…' : `Simpan ${olahan.items.length} nilai`}</Button
			>
			{#if jumlahSalah}<span class="text-red-700">{jumlahSalah} isian belum benar</span>{/if}
			<span style="color:var(--muted)"
				>Enter pindah ke bawah. Yang tidak diisi dibiarkan belum ada nilainya, tidak dianggap nol.</span
			>
		</div>
	{/if}
{/if}
