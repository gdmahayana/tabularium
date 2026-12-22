<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Kualitas Data: temuan validasi, perbaikan nilai, aturan, dan riwayat perbaikan per
     dataset-periode (docs/spec/validasi-silang.md, docs/spec/perbaikan-data.md). -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { api, type Dataset, type DatasetPeriod, type HasilPeriksa, type Temuan } from '#lib/api';
	import Tabs from '#lib/ui/Tabs.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import DaftarTemuan from '#lib/kualitas/DaftarTemuan.svelte';
	import PerbaikiData from '#lib/kualitas/PerbaikiData.svelte';
	import DaftarAturan from '#lib/kualitas/DaftarAturan.svelte';
	import RiwayatPerbaikan from '#lib/kualitas/RiwayatPerbaikan.svelte';

	let datasets = $state<Dataset[]>([]);
	let daftarPeriode = $state<DatasetPeriod[]>([]);
	let datasetId = $state(0);
	let periode = $state('');
	let hasil = $state<HasilPeriksa | null>(null);
	let tab = $state('temuan');
	let memuat = $state(true);
	let galat = $state('');
	let pesan = $state('');

	let cari = $state('');
	let sorot = $state<number[]>([]);
	let jumlahUbah = $state(0);
	/** Baris bebas diperbaiki per baris di Katalog Data, bukan di tabel nilai. */
	const bebas = $derived(datasets.find((d) => d.id === datasetId)?.row_kind === 'bebas');
	const bermasalah = $derived(
		new Set((hasil?.temuan ?? []).flatMap((t) => (t.unit_id === null ? [] : [t.unit_id])))
	);

	onMount(async () => {
		try {
			datasets = await api.dataset.daftar();
			const minta = Number(page.url.searchParams.get('dataset'));
			const awal = datasets.find((d) => d.id === minta) ?? datasets.at(0);
			if (awal) await pilihDataset(awal.id, page.url.searchParams.get('periode'));
		} catch (e) {
			galat = String(e);
		} finally {
			memuat = false;
		}
	});

	async function pilihDataset(id: number, p?: string | null) {
		datasetId = id;
		daftarPeriode = await api.periode.daftar(id);
		const awal = daftarPeriode.find((x) => x.period_value === p) ?? daftarPeriode.at(0);
		if (tab !== 'aturan') tab = 'temuan';
		await pilihPeriode(awal?.period_value ?? null);
	}

	async function pilihPeriode(p: string | null) {
		hasil = null;
		cari = '';
		sorot = [];
		pesan = '';
		galat = '';
		jumlahUbah = 0;
		if (p === null) return;
		periode = p;
		await periksa();
	}

	async function periksa() {
		try {
			hasil = await api.kualitas.periksa(datasetId, periode);
		} catch (e) {
			galat = String(e);
		}
	}

	// Pindah dataset atau periode membuang isian yang belum disimpan, jadi tanya dulu.
	let tunda = $state<(() => Promise<void>) | null>(null);
	let dlgBuang = $state(false);
	let versiPilihan = $state(0); // mengembalikan tampilan <select> bila batal
	async function pindah(aksi: () => Promise<void>) {
		if (jumlahUbah > 0) {
			tunda = aksi;
			dlgBuang = true;
			versiPilihan++;
		} else {
			try {
				await aksi();
			} catch (e) {
				galat = String(e);
			}
		}
	}

	function perbaiki(t: Temuan) {
		// Temuan tingkat kabupaten menyangkut semua wilayah, jadi tabel tidak disaring.
		cari = t.unit_level === 'kabupaten' || t.unit_level === 'total' ? '' : (t.unit_name ?? '');
		sorot = t.variable_ids;
		tab = 'perbaiki';
	}

	async function disimpan(n: number) {
		await periksa();
		pesan = `${n} nilai diperbaiki.`;
		cari = '';
		sorot = [];
		tab = 'temuan';
	}
</script>

<div class="p-6 max-w-[1200px] flex flex-col gap-4">
	<h1 class="text-xl font-semibold">Kualitas Data</h1>
	{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
	{#if memuat}
		<p class="text-sm" style="color:var(--muted)">Memuat…</p>
	{:else if datasets.length === 0}
		<EmptyState judul="Belum ada dataset">Buat dataset dulu di Katalog dan metadata.</EmptyState>
	{:else}
		{#key versiPilihan}
			<div class="flex flex-wrap items-center gap-3 text-sm">
				<select
					aria-label="Dataset"
					value={datasetId}
					onchange={(e) => {
						const id = Number(e.currentTarget.value);
						pindah(() => pilihDataset(id));
					}}
					class="border rounded px-2 py-1.5 bg-white max-w-96"
					style="border-color:var(--border)"
				>
					{#each datasets as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
				</select>
				{#if daftarPeriode.length}
					<select
						aria-label="Periode"
						value={periode}
						onchange={(e) => {
							const p = e.currentTarget.value;
							pindah(() => pilihPeriode(p));
						}}
						class="border rounded px-2 py-1.5 bg-white"
						style="border-color:var(--border)"
					>
						{#each daftarPeriode as x (x.id)}<option value={x.period_value}
								>{x.period_value || 'Tanpa periode'}</option
							>{/each}
					</select>
				{/if}
				{#if hasil}<StatusBadge status={hasil.periode.status} />{/if}
			</div>
		{/key}

		{#if !hasil && !galat}
			<EmptyState judul="Belum ada data">Impor data dataset ini dulu.</EmptyState>
		{:else if hasil}
			<p class="text-sm" role="status">
				{#if pesan}<span style="color:#166534">{pesan}</span>{/if}
				{#if !hasil.ada_data}
					Periode ini belum punya data.
				{:else if hasil.periode.status !== 'draf'}
					Data ini sudah melewati pemeriksaan.
				{:else if hasil.siap}
					Data siap ditandai Diperiksa. <a class="underline" href="/persetujuan">Buka Persetujuan</a
					>
				{:else if !hasil.galat && !hasil.tanpa_catatan}
					Data sudah baik.
					<a class="underline" href="/katalog/{datasetId}?tab=metadata">Lengkapi metadatanya</a> sebelum
					ditandai Diperiksa.
				{:else}
					Sebelum bisa ditandai Diperiksa:
					{[
						hasil.galat ? `perbaiki ${hasil.galat} galat` : '',
						hasil.tanpa_catatan ? `beri catatan pada ${hasil.tanpa_catatan} peringatan` : '',
						hasil.metadata_kurang ? 'lengkapi metadata' : ''
					]
						.filter(Boolean)
						.join(', ')}.
				{/if}
			</p>
			<div>
				<Tabs
					tabs={[
						{ nilai: 'temuan', label: `Temuan (${hasil.temuan.length})` },
						...(bebas
							? []
							: [
									{
										nilai: 'perbaiki',
										label: jumlahUbah ? `Perbaiki data (${jumlahUbah})` : 'Perbaiki data'
									},
									{ nilai: 'riwayat', label: 'Riwayat perbaikan' }
								]),
						{ nilai: 'aturan', label: 'Aturan' }
					]}
					bind:aktif={tab}
				/>
				{#key `${datasetId}|${periode}`}
					{#if tab === 'temuan'}
						{#if bebas && hasil.temuan.length}
							<p class="text-sm mb-3">
								<a
									class="underline"
									href="/katalog/{datasetId}?tab=data&periode={encodeURIComponent(periode)}"
									>Perbaiki barisnya di Katalog Data</a
								>, atau impor ulang berkas yang sudah dibetulkan.
							</p>
						{/if}
						<DaftarTemuan {hasil} onperbaiki={perbaiki} onberubah={periksa} />
					{:else if tab === 'riwayat'}
						<RiwayatPerbaikan {datasetId} {periode} />
					{:else if tab === 'aturan'}
						<DaftarAturan {datasetId} onberubah={periksa} />
					{/if}
					<!-- Tetap terpasang agar isian yang belum disimpan tidak hilang saat pindah tab. -->
					{#if !bebas}<div hidden={tab !== 'perbaiki'}>
							<PerbaikiData
								{datasetId}
								{periode}
								status={hasil.periode.status}
								bind:cari
								{sorot}
								{bermasalah}
								bind:jumlahUbah
								ondisimpan={disimpan}
							/>
						</div>{/if}
				{/key}
			</div>
		{/if}
	{/if}
</div>

<ConfirmDialog
	bind:terbuka={dlgBuang}
	judul="Buang perubahan?"
	pesan={`${jumlahUbah} perubahan belum disimpan dan akan hilang.`}
	labelKonfirmasi="Buang"
	bahaya
	onkonfirmasi={async () => {
		jumlahUbah = 0;
		await tunda?.();
	}}
/>
