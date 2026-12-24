<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Beranda saat belum ada dataset: tiga langkah awal. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import { api, type DaftarAcuan } from '#lib/api';
	import { acuanBerisi } from '#lib/format-acuan';
	import DialogBaru from '#lib/acuan/DialogBaru.svelte';
	import ImporIsian from '#lib/ImporIsian.svelte';
	import Button from '#lib/ui/Button.svelte';

	let { onselesai }: { onselesai: () => void | Promise<void> } = $props();

	let acuan = $state<DaftarAcuan[]>([]);
	let lewati = $state(false);
	let dlgWilayah = $state(false);
	let galat = $state('');
	const wilayah = $derived(acuanBerisi(acuan).find((d) => d.kind === 'wilayah') ?? null);

	async function muat() {
		try {
			acuan = await api.acuan.daftar();
		} catch (e) {
			galat = String(e);
		}
	}
	onMount(muat);
</script>

{#snippet nomor(n: string, warna: string)}
	<span
		aria-hidden="true"
		class="w-6 h-6 rounded-full shrink-0 flex items-center justify-center text-xs font-semibold {warna}"
		>{n}</span
	>
{/snippet}

<div class="flex flex-col gap-4">
	<div>
		<h1 class="text-xl font-semibold">Mulai memakai Tabularium</h1>
		<p class="text-sm mt-1" style="color:var(--muted)">
			Setelah tiga langkah ini, dasbor muncul di halaman ini.
		</p>
	</div>
	{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
	<ol class="rounded-lg border bg-white text-sm max-w-[820px]" style="border-color:var(--border)">
		<li class="flex flex-wrap items-center gap-3 px-4 py-3">
			{#if wilayah}
				{@render nomor('✓', 'bg-green-100 text-green-800')}
				<div class="flex-1 min-w-[240px]">
					<div class="font-semibold">Daftar wilayah siap</div>
					<div style="color:var(--muted)">{wilayah.name}</div>
				</div>
			{:else}
				{@render nomor('1', lewati ? 'bg-gray-100 text-gray-600' : 'bg-blue-600 text-white')}
				<div class="flex-1 min-w-[240px]">
					<div class="font-semibold">Siapkan daftar wilayah</div>
					<div style="color:var(--muted)">
						Ambil daftar kecamatan dan desa kabupaten Anda. Lewati bila data Anda tidak memakai
						wilayah.
					</div>
				</div>
				{#if !lewati}<Button varian="teks" onclick={() => (lewati = true)}>Lewati</Button>{/if}
				<Button varian={lewati ? 'kedua' : 'utama'} onclick={() => (dlgWilayah = true)}
					>Ambil daftar wilayah</Button
				>
			{/if}
		</li>
		<li
			class="flex flex-wrap items-center gap-3 px-4 py-3 border-t"
			style="border-color:var(--border)"
		>
			{@render nomor('2', 'bg-blue-600 text-white')}
			<div class="flex-1 min-w-[240px]">
				<div class="font-semibold">Buat dataset</div>
				<div style="color:var(--muted)">
					Impor susunannya dari Excel, atau buat sendiri di Katalog.
				</div>
			</div>
			<Button onclick={() => goto(resolve('/katalog?baru'))}>Buat sendiri</Button>
			<ImporIsian
				label="Impor susunan"
				varian={wilayah || lewati ? 'utama' : 'kedua'}
				{onselesai}
			/>
		</li>
		<li
			class="flex flex-wrap items-center gap-3 px-4 py-3 border-t"
			style="border-color:var(--border)"
		>
			{@render nomor('3', 'bg-gray-100 text-gray-600')}
			<div class="flex-1 min-w-[240px]">
				<div class="font-semibold text-gray-600">Impor data</div>
				<div style="color:var(--muted)">Bisa dilakukan setelah ada dataset.</div>
			</div>
		</li>
	</ol>
	<p class="text-sm" style="color:var(--muted)">
		Sudah punya cadangan?
		<a href={resolve('/pengaturan')} class="underline" style="color:var(--primary)"
			>Pulihkan cadangan</a
		>
	</p>
</div>

<DialogBaru
	bind:terbuka={dlgWilayah}
	wilayah
	onselesai={async () => {
		dlgWilayah = false;
		await muat();
	}}
/>
