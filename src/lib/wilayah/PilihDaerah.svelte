<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Formulir memilih daerah dan instansi: dari rujukan nasional atau berkas sendiri. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { open } from '@tauri-apps/plugin-dialog';
	import { api, type PilihanDaerah } from '#lib/api';
	import { daerah } from '#lib/daerah.svelte';
	import { ringkasIsi } from '#lib/format-wilayah';
	import Button from '#lib/ui/Button.svelte';

	let { onselesai }: { onselesai: () => void | Promise<void> } = $props();

	let provinsi = $state<PilihanDaerah[]>([]);
	let kabupaten = $state<PilihanDaerah[]>([]);
	let kodeProv = $state('');
	let kodeKab = $state('');
	let berkas = $state<string | null>(null);
	let instansi = $state(daerah.profil?.instansi ?? 'Dinas Pemberdayaan Masyarakat dan Desa');
	let singkatan = $state(daerah.profil?.singkatan ?? 'DPMD');
	let proses = $state(false);
	let galat = $state('');

	const terpilih = $derived(kabupaten.find((k) => k.kode === kodeKab) ?? null);

	onMount(async () => {
		try {
			provinsi = await api.daerah.pilihan(null);
		} catch (e) {
			galat = String(e);
		}
	});

	async function gantiProvinsi() {
		kodeKab = '';
		kabupaten = [];
		try {
			kabupaten = await api.daerah.pilihan(kodeProv);
		} catch (e) {
			galat = String(e);
		}
	}

	async function pilihBerkas() {
		const path = await open({ filters: [{ name: 'Excel atau CSV', extensions: ['xlsx', 'csv'] }] });
		if (typeof path === 'string') berkas = path;
	}

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		proses = true;
		galat = '';
		try {
			await api.daerah.pilih({ kode: berkas ? null : kodeKab, berkas, instansi, singkatan });
			await onselesai();
		} catch (err) {
			galat = String(err);
		} finally {
			proses = false;
		}
	}
</script>

<form onsubmit={simpan} class="flex flex-col gap-4 text-sm">
	{#if berkas}
		<div class="flex items-center justify-between gap-3">
			<span>Berkas: <b>{berkas.split(/[\\/]/).pop()}</b></span>
			<Button varian="teks" onclick={() => (berkas = null)}>Pilih dari daftar saja</Button>
		</div>
	{:else}
		<label class="flex flex-col gap-1">
			<span class="font-medium">Provinsi</span>
			<select bind:value={kodeProv} onchange={gantiProvinsi} class="kotak" required>
				<option value="" disabled>Pilih…</option>
				{#each provinsi as p (p.kode)}<option value={p.kode}>{p.nama}</option>{/each}
			</select>
		</label>
		<label class="flex flex-col gap-1">
			<span class="font-medium">Kabupaten atau kota</span>
			<select bind:value={kodeKab} class="kotak" required disabled={kabupaten.length === 0}>
				<option value="" disabled>Pilih…</option>
				{#each kabupaten as k (k.kode)}<option value={k.kode}>{k.nama}</option>{/each}
			</select>
			{#if terpilih}<span style="color:var(--muted)">{ringkasIsi(terpilih)}</span>{/if}
		</label>
		<div>
			<Button varian="teks" onclick={pilihBerkas}
				>Daerah tidak ada? Pakai berkas Excel atau CSV</Button
			>
		</div>
	{/if}
	<div class="grid grid-cols-[1fr_8rem] gap-3">
		<label class="flex flex-col gap-1">
			<span class="font-medium">Nama instansi</span>
			<input bind:value={instansi} class="kotak" required />
		</label>
		<label class="flex flex-col gap-1">
			<span class="font-medium">Singkatan</span>
			<input bind:value={singkatan} class="kotak" required />
		</label>
	</div>
	{#if galat}<p role="alert" style="color:var(--danger)">{galat}</p>{/if}
	<div class="flex justify-end">
		<Button varian="utama" type="submit" disabled={proses || (!berkas && !kodeKab)}>
			{proses ? 'Menyiapkan…' : 'Pakai daerah ini'}
		</Button>
	</div>
</form>

<style>
	.kotak {
		width: 100%;
		border: 1px solid var(--border);
		border-radius: 0.25rem;
		padding: 0.375rem 0.5rem;
		background: #fff;
	}
	.kotak:disabled {
		background: var(--bg);
	}
</style>
