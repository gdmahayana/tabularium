<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Aturan validasi satu dataset: aturan standar (otomatis) dan aturan silang buatan operator. -->
<script lang="ts">
	import { api, type Aturan } from '#lib/api';
	import ImporIsian from '#lib/ImporIsian.svelte';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import DialogAturan from './DialogAturan.svelte';

	let { datasetId, onberubah }: { datasetId: number; onberubah: () => Promise<void> } = $props();

	let aturan = $state<Aturan[]>([]);
	let galat = $state('');
	let dlg = $state(false);
	let diubah = $state<Aturan | null>(null);
	let aksi = $state<{ a: Aturan; jenis: 'aktif' | 'hapus' } | null>(null);
	let dlgAksi = $state(false);

	const PER_VARIABEL = ['completeness', 'validity', 'period_change'];
	const umum = $derived(aturan.filter((a) => a.params.baris || !PER_VARIABEL.includes(a.kind)));
	const perVariabel = $derived(
		aturan.filter((a) => !a.params.baris && PER_VARIABEL.includes(a.kind))
	);

	async function muat() {
		try {
			aturan = await api.kualitas.aturan(datasetId);
		} catch (e) {
			galat = String(e);
		}
	}
	muat();

	async function segarkan() {
		await muat();
		await onberubah();
	}

	function buka(a: Aturan | null) {
		diubah = a;
		dlg = true;
	}

	async function jalankan(alasan: string) {
		if (!aksi) return;
		if (aksi.jenis === 'hapus') await api.kualitas.hapusAturan(aksi.a.id, alasan);
		else await api.kualitas.aturAktif(aksi.a.id, !aksi.a.active, alasan);
		await segarkan();
	}
</script>

{#snippet baris(a: Aturan)}
	<li
		class="flex items-center justify-between gap-4 px-4 py-2 border-t first:border-t-0"
		style="border-color:var(--border)"
	>
		<span class={a.active ? '' : 'line-through opacity-60'}>{a.judul}</span>
		<span class="flex items-center gap-1 shrink-0">
			<span class="text-xs mr-2" style="color:{a.severity === 'fail' ? '#991b1b' : '#92400e'}"
				>{a.active ? (a.severity === 'fail' ? 'Galat' : 'Peringatan') : 'Dimatikan'}</span
			>
			{#if !a.params.baris}<Button varian="teks" onclick={() => buka(a)}>Ubah</Button>{/if}
			<Button
				varian="teks"
				onclick={() => {
					aksi = { a, jenis: 'aktif' };
					dlgAksi = true;
				}}>{a.active ? 'Matikan' : 'Nyalakan'}</Button
			>
			{#if a.origin === 'pengguna'}
				<Button
					varian="teks"
					onclick={() => {
						aksi = { a, jenis: 'hapus' };
						dlgAksi = true;
					}}>Hapus</Button
				>
			{/if}
		</span>
	</li>
{/snippet}

{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
<div class="flex items-start justify-between gap-4 mb-3">
	<p class="text-sm max-w-[640px]" style="color:var(--muted)">
		Galat harus diperbaiki sebelum data bisa ditandai Diperiksa. Peringatan cukup diberi catatan.
	</p>
	<div class="flex gap-2 shrink-0">
		<ImporIsian lembar={['Aturan']} {datasetId} onselesai={segarkan} />
		<Button varian="utama" onclick={() => buka(null)}>Tambah aturan</Button>
	</div>
</div>
<ul class="rounded-lg border bg-white text-sm" style="border-color:var(--border)">
	{#each umum as a (a.id)}{@render baris(a)}{/each}
</ul>
{#if perVariabel.length}
	<details class="mt-3 rounded-lg border bg-white text-sm" style="border-color:var(--border)">
		<summary class="px-4 py-2.5 cursor-pointer font-medium"
			>Aturan per variabel ({perVariabel.length})</summary
		>
		<ul class="border-t" style="border-color:var(--border)">
			{#each perVariabel as a (a.id)}{@render baris(a)}{/each}
		</ul>
	</details>
{/if}

{#if dlg}
	<DialogAturan {datasetId} aturan={diubah} ontutup={() => (dlg = false)} onsimpan={segarkan} />
{/if}
<ConfirmDialog
	bind:terbuka={dlgAksi}
	judul={aksi?.jenis === 'hapus'
		? 'Hapus aturan?'
		: aksi?.a.active
			? 'Matikan aturan?'
			: 'Nyalakan aturan?'}
	pesan={aksi?.a.judul ?? ''}
	labelKonfirmasi={aksi?.jenis === 'hapus' ? 'Hapus' : aksi?.a.active ? 'Matikan' : 'Nyalakan'}
	mintaAlasan
	onkonfirmasi={jalankan}
/>
