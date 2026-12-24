<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Tombol dan dialog impor isian formulir: unduh templat, pilih berkas, tinjau, lalu simpan
     (docs/spec/impor-isian.md). -->
<script lang="ts">
	import { open, save } from '@tauri-apps/plugin-dialog';
	import { api, type HasilIsian, type ItemIsian } from '#lib/api';
	import { namaDariJalur } from '#lib/format';
	import { akanDisimpan, kelompokIsian, ringkasIsian, STATUS_ISIAN } from '#lib/format-isian';
	import Button from '#lib/ui/Button.svelte';

	let {
		lembar = [],
		datasetId = null,
		label = 'Impor',
		varian = 'kedua',
		onselesai
	}: {
		/** Lembar di templatnya; kosong berarti semua. Berkasnya sendiri boleh memuat lembar lain. */
		lembar?: string[];
		/** Dataset yang sedang dibuka, dipakai bila kolom Dataset di berkas kosong. */
		datasetId?: number | null;
		label?: string;
		varian?: 'utama' | 'kedua';
		/** Dipanggil saat dialog ditutup sesudah ada yang tersimpan. */
		onselesai: () => void | Promise<void>;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let berkas = $state('');
	let hasil = $state<HasilIsian | null>(null);
	let tersimpan = $state(false);
	let proses = $state(false);
	let galat = $state('');
	let pesan = $state('');

	const uid = $props.id();
	const namaBerkas = $derived(namaDariJalur(berkas));
	const kelompok = $derived(kelompokIsian(hasil?.items ?? []));
	const salah = $derived((hasil?.items ?? []).filter((i) => i.status === 'galat'));
	const disimpan = $derived(akanDisimpan(hasil?.items ?? []));

	const WARNA: Record<ItemIsian['status'], string> = {
		baru: '#166534',
		dilengkapi: '#1d4ed8',
		ada: 'var(--muted)',
		galat: 'var(--danger)'
	};

	function buka() {
		berkas = galat = pesan = '';
		hasil = null;
		tersimpan = false;
		dialog?.showModal();
	}

	async function kerjakan(aksi: () => Promise<void>) {
		proses = true;
		galat = pesan = '';
		try {
			await aksi();
		} catch (e) {
			galat = String(e);
		} finally {
			proses = false;
		}
	}

	const unduhTemplat = () =>
		kerjakan(async () => {
			const nama =
				lembar.length === 1 ? lembar[0].toLowerCase().replaceAll(' ', '-') : 'susunan-dataset';
			const path = await save({
				defaultPath: `templat-${nama}.xlsx`,
				filters: [{ name: 'Excel', extensions: ['xlsx'] }]
			});
			if (!path) return;
			await api.isian.templat(path, lembar);
			pesan = 'Templat tersimpan. Cara mengisi tiap kolom ada di lembar Petunjuk.';
		});

	const periksa = (path: string) =>
		kerjakan(async () => {
			hasil = null;
			berkas = path;
			hasil = await api.isian.periksa(path, datasetId);
		});

	async function pilihBerkas() {
		const path = await open({ filters: [{ name: 'Excel atau CSV', extensions: ['xlsx', 'csv'] }] });
		if (typeof path === 'string') await periksa(path);
	}

	const simpan = () =>
		kerjakan(async () => {
			hasil = await api.isian.terapkan(berkas, datasetId);
			tersimpan = true;
		});

	async function ditutup() {
		if (tersimpan) await onselesai();
	}
</script>

{#snippet daftar(items: ItemIsian[])}
	<ul class="rounded border" style="border-color:var(--border)">
		{#each items as i, n (n)}
			<li
				class="px-3 py-1.5 border-t first:border-t-0 flex justify-between gap-4"
				style="border-color:var(--border)"
			>
				<span class="min-w-0 break-words">
					{i.nama}
					{#if i.pesan}<span class="block text-xs" style="color:var(--muted)">{i.pesan}</span>{/if}
				</span>
				<span class="shrink-0 text-xs text-right pt-0.5" style="color:{WARNA[i.status]}"
					>{STATUS_ISIAN[i.status]}{#if i.status === 'galat'}<span class="block"
							>{i.lembar}, baris {i.baris}</span
						>{/if}</span
				>
			</li>
		{/each}
	</ul>
{/snippet}

<Button {varian} onclick={buka}>{label}</Button>

<dialog
	bind:this={dialog}
	onclose={ditutup}
	aria-labelledby="{uid}-judul"
	class="rounded-lg p-0 w-[680px] max-w-[95vw] m-auto text-left"
>
	<div class="flex flex-col max-h-[85vh] text-sm">
		<h2 id="{uid}-judul" class="text-base font-semibold px-5 pt-4 pb-3">
			Impor {lembar.length === 1 ? lembar[0].toLowerCase() : 'susunan dataset'} dari berkas
		</h2>
		<div class="px-5 pb-4 overflow-y-auto flex flex-col gap-4">
			{#if tersimpan && hasil}
				<p role="status" style="color:#166534">Tersimpan: {ringkasIsian(hasil.items)}.</p>
			{:else if hasil}
				<p>
					<span class="font-medium">{namaBerkas}</span>: {ringkasIsian(hasil.items)}.
					{#if salah.length}
						Belum ada yang bisa disimpan. Perbaiki berkasnya, lalu periksa ulang.
					{:else if disimpan === 0}
						Tidak ada yang perlu disimpan.
					{:else}
						Belum ada yang tersimpan sampai Anda menekan Simpan.
					{/if}
				</p>
			{:else}
				<p style="color:var(--muted)">
					Isi templatnya di Excel, lalu pilih berkasnya di sini. Hasilnya ditampilkan dulu sebelum
					disimpan, dan isian yang sudah ada tidak ditimpa.
				</p>
				<div class="flex flex-wrap gap-2">
					<Button varian="utama" onclick={pilihBerkas} disabled={proses}
						>Pilih berkas Excel atau CSV</Button
					>
					<Button onclick={unduhTemplat} disabled={proses}>Unduh templat</Button>
				</div>
			{/if}
			{#if hasil}
				{#each hasil.catatan as c (c)}<p style="color:#92400e">{c}</p>{/each}
				{#if salah.length}
					<section>
						<h3 class="font-medium mb-1">Perlu diperbaiki ({salah.length})</h3>
						{@render daftar(salah)}
					</section>
				{/if}
				{#each kelompok as k (k.lembar)}
					{@const isi = k.items.filter((i) => i.status !== 'galat')}
					{#if isi.length}
						<section>
							<h3 class="font-medium mb-1">{k.lembar} ({isi.length})</h3>
							{@render daftar(isi)}
						</section>
					{/if}
				{/each}
			{/if}
			{#if proses}<p role="status" style="color:var(--muted)">Memproses…</p>{/if}
			{#if pesan}<p role="status" style="color:#166534">{pesan}</p>{/if}
			{#if galat}<p role="alert" style="color:var(--danger)">{galat}</p>{/if}
		</div>
		<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
			<Button onclick={() => dialog?.close()} disabled={proses}>Tutup</Button>
			{#if berkas && !tersimpan}
				<Button onclick={pilihBerkas} disabled={proses}>Pilih berkas lain</Button>
				{#if galat || salah.length}
					<Button varian="utama" onclick={() => periksa(berkas)} disabled={proses}
						>Periksa ulang</Button
					>
				{:else if disimpan > 0}
					<Button varian="utama" onclick={simpan} disabled={proses}>Simpan {disimpan} isian</Button>
				{/if}
			{/if}
		</div>
	</div>
</dialog>
