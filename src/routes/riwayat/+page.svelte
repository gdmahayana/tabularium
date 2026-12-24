<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Riwayat perubahan semua data (docs/spec/riwayat-perubahan.md). -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { save } from '@tauri-apps/plugin-dialog';
	import { api, type Dataset, type SaringanRiwayat } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import DaftarRiwayat from '#lib/riwayat/DaftarRiwayat.svelte';
	import { batasWaktu, JENIS_PERUBAHAN, zonaWaktu } from '#lib/format-riwayat';

	let datasets = $state<Pick<Dataset, 'id' | 'name'>[]>([]);
	let datasetId = $state(0);
	let jenis = $state<SaringanRiwayat['jenis']>('');
	let dari = $state('');
	let sampai = $state('');
	let jumlah = $state(0);
	let mencetak = $state(false);
	let pesan = $state('');
	let galat = $state('');

	const terbalik = $derived(dari !== '' && sampai !== '' && dari > sampai);
	const disaring = $derived(datasetId !== 0 || jenis !== '' || dari !== '' || sampai !== '');
	const saringan = $derived<SaringanRiwayat>({
		dataset_id: datasetId || null,
		jenis,
		dari: batasWaktu(dari),
		sampai: batasWaktu(sampai, true)
	});

	onMount(async () => {
		try {
			const [aktif, arsip] = await Promise.all([api.dataset.daftar(), api.arsip.daftar()]);
			datasets = [
				...aktif,
				...arsip.dataset.map((d) => ({ id: d.id, name: `${d.name} (diarsipkan)` }))
			];
		} catch (e) {
			galat = String(e);
		}
	});

	function hapusSaringan() {
		datasetId = 0;
		jenis = '';
		dari = sampai = '';
	}

	const tanggal = (t: string) => t.split('-').reverse().join('/');

	async function cetak() {
		pesan = galat = '';
		const rentang =
			dari || sampai
				? `${dari ? tanggal(dari) : 'awal'} sampai ${sampai ? tanggal(sampai) : 'sekarang'}`
				: 'Semua';
		const keterangan: [string, string][] = [
			['Dataset', datasets.find((d) => d.id === datasetId)?.name ?? 'Semua'],
			['Jenis perubahan', JENIS_PERUBAHAN.find((j) => j.nilai === jenis)?.label ?? 'Semua'],
			['Tanggal', rentang]
		];
		try {
			const path = await save({
				defaultPath: 'Riwayat perubahan.pdf',
				filters: [{ name: 'PDF', extensions: ['pdf'] }]
			});
			if (!path) return;
			mencetak = true;
			const n = await api.riwayat.cetak({ ...saringan }, keterangan, zonaWaktu(), path);
			pesan = `${n} perubahan disimpan ke PDF.`;
		} catch (e) {
			galat = String(e);
		} finally {
			mencetak = false;
		}
	}
</script>

<div class="p-6 max-w-[900px] flex flex-col gap-4">
	<div class="flex items-center justify-between gap-4">
		<h1 class="text-xl font-semibold">Riwayat perubahan</h1>
		<Button onclick={cetak} disabled={mencetak || jumlah === 0 || terbalik}>
			{mencetak ? 'Menyimpan…' : 'Simpan PDF'}
		</Button>
	</div>

	<div class="flex flex-wrap items-center gap-3 text-sm">
		<select
			aria-label="Dataset"
			bind:value={datasetId}
			class="border rounded px-2 py-1.5 bg-white max-w-64"
			style="border-color:var(--border)"
		>
			<option value={0}>Semua dataset</option>
			{#each datasets as d (d.id)}<option value={d.id}>{d.name}</option>{/each}
		</select>
		<select
			aria-label="Jenis perubahan"
			bind:value={jenis}
			class="border rounded px-2 py-1.5 bg-white"
			style="border-color:var(--border)"
		>
			{#each JENIS_PERUBAHAN as j (j.nilai)}<option value={j.nilai}>{j.label}</option>{/each}
		</select>
		<label class="flex items-center gap-2">
			Dari
			<input
				type="date"
				bind:value={dari}
				class="border rounded px-2 py-1 bg-white"
				style="border-color:var(--border)"
			/>
		</label>
		<label class="flex items-center gap-2">
			sampai
			<input
				type="date"
				bind:value={sampai}
				class="border rounded px-2 py-1 bg-white"
				style="border-color:var(--border)"
			/>
		</label>
		{#if disaring}<Button varian="teks" onclick={hapusSaringan}>Hapus saringan</Button>{/if}
	</div>

	{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
	{#if pesan}<p class="text-sm text-green-700" role="status">{pesan}</p>{/if}
	{#if terbalik}
		<p class="text-sm text-red-700" role="alert">Tanggal awal melewati tanggal akhir.</p>
	{:else}
		<DaftarRiwayat {saringan} {disaring} bind:jumlah />
	{/if}
</div>
