<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Kolom dataset baris bebas. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { api, type DaftarAcuan, type Kolom } from '#lib/api';
	import { label } from '#lib/labels';
	import ImporIsian from '#lib/ImporIsian.svelte';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import DialogKolom from './DialogKolom.svelte';

	let { datasetId, onberubah }: { datasetId: number; onberubah: () => void | Promise<void> } =
		$props();

	let kolom = $state<Kolom[] | null>(null);
	let daftar = $state<DaftarAcuan[]>([]);
	let galat = $state('');
	let dialog = $state<{ kolom: Kolom | null } | null>(null);
	let arsip = $state<Kolom | null>(null);
	let dlgArsip = $state(false);

	async function muat() {
		try {
			[kolom, daftar] = await Promise.all([api.baris.kolom(datasetId), api.acuan.daftar()]);
		} catch (e) {
			galat = String(e);
		}
	}
	async function segarkan() {
		await muat();
		await onberubah();
	}
	onMount(muat);

	const peran = (k: Kolom) =>
		[
			k.role === 'key' ? 'Pengenal baris' : k.role === 'group' ? 'Rincian rekap' : '',
			k.is_required ? 'Wajib' : '',
			k.is_personal ? 'Data pribadi' : ''
		]
			.filter(Boolean)
			.join(', ');
</script>

{#if galat}<p class="text-sm text-red-700 mb-3" role="alert">{galat}</p>{/if}
{#if kolom}
	<div class="flex justify-end gap-2 mb-3">
		<ImporIsian lembar={['Kolom']} {datasetId} onselesai={segarkan} />
		<Button varian="utama" onclick={() => (dialog = { kolom: null })}>Tambah kolom</Button>
	</div>
	{#if kolom.length === 0}
		<EmptyState judul="Belum ada kolom">
			Tambahkan di sini, atau <a class="underline" href="/pengumpulan?dataset={datasetId}"
				>impor berkas</a
			> dan kolomnya dibuat dari judul di berkas.
		</EmptyState>
	{:else}
		<div class="rounded-lg border overflow-auto bg-white" style="border-color:var(--border)">
			<table class="w-full text-sm">
				<thead class="text-left" style="background:var(--bg)">
					<tr>
						<th class="px-4 py-2 font-medium">Nama</th>
						<th class="px-4 py-2 font-medium">Isinya</th>
						<th class="px-4 py-2 font-medium">Satuan</th>
						<th class="px-4 py-2 font-medium">Keterangan</th>
						<th class="px-4 py-2"><span class="sr-only">Tindakan</span></th>
					</tr>
				</thead>
				<tbody>
					{#each kolom as k (k.id)}
						<tr class="border-t" style="border-color:var(--border)">
							<td class="px-4 py-2 font-medium" title={k.definition}>{k.name}</td>
							<td class="px-4 py-2"
								>{k.data_type === 'list'
									? `Pilihan dari daftar ${k.list_name}`
									: label('tipe_data', k.data_type)}</td
							>
							<td class="px-4 py-2">{k.unit ?? ''}</td>
							<td class="px-4 py-2" style="color:var(--muted)">{peran(k)}</td>
							<td class="px-4 py-2 text-right whitespace-nowrap">
								<Button varian="teks" onclick={() => (dialog = { kolom: k })}>Ubah</Button>
								{#if k.role !== 'group'}
									<Button
										varian="teks"
										onclick={() => {
											arsip = k;
											dlgArsip = true;
										}}>Arsipkan</Button
									>
								{/if}
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
{/if}

{#if dialog}
	<DialogKolom
		{datasetId}
		{daftar}
		kolom={dialog.kolom}
		ontutup={() => (dialog = null)}
		onsimpan={segarkan}
	/>
{/if}
<ConfirmDialog
	bind:terbuka={dlgArsip}
	judul="Arsipkan kolom?"
	pesan={`Kolom ${arsip?.name ?? ''} disembunyikan dari tabel dan formulir. Isinya tetap tersimpan.`}
	labelKonfirmasi="Arsipkan"
	onkonfirmasi={async () => {
		if (arsip) await api.baris.arsipkanKolom(arsip.id);
		await segarkan();
	}}
/>
