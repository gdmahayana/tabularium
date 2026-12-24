<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Daftar baru: diketik atau ditempel sendiri, atau diambil dari rujukan wilayah nasional. -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { api, type PilihanRujukan } from '#lib/api';
	import { ringkasIsi } from '#lib/format-acuan';
	import Button from '#lib/ui/Button.svelte';

	let {
		terbuka = $bindable(false),
		wilayah = false,
		onselesai
	}: {
		terbuka?: boolean;
		/** Langsung buka pilihan rujukan wilayah nasional. */
		wilayah?: boolean;
		onselesai: (id: number) => void | Promise<void>;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let cara = $state<'sendiri' | 'rujukan'>('sendiri');
	let nama = $state('');
	let isi = $state('');
	let provinsi = $state<PilihanRujukan[]>([]);
	let kabupaten = $state<PilihanRujukan[]>([]);
	let kodeProv = $state('');
	let kodeKab = $state('');
	let proses = $state(false);
	let galat = $state('');

	const terpilih = $derived(kabupaten.find((k) => k.kode === kodeKab) ?? null);

	$effect(() => {
		if (!dialog) return;
		if (terbuka && !dialog.open) {
			nama = isi = kodeProv = kodeKab = galat = '';
			kabupaten = [];
			dialog.showModal();
			if (wilayah) {
				cara = 'rujukan';
				untrack(pilihRujukan);
			}
		} else if (!terbuka && dialog.open) dialog.close();
	});

	async function pilihRujukan() {
		try {
			if (provinsi.length === 0) provinsi = await api.acuan.pilihanRujukan(null);
		} catch (e) {
			galat = String(e);
		}
	}

	async function gantiProvinsi() {
		kodeKab = '';
		try {
			kabupaten = await api.acuan.pilihanRujukan(kodeProv);
		} catch (e) {
			galat = String(e);
		}
	}

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		proses = true;
		galat = '';
		try {
			const id =
				cara === 'sendiri'
					? await api.acuan.buat(nama, isi.split('\n'))
					: await api.acuan.pasangRujukan(kodeKab === 'semua' ? kodeProv : kodeKab);
			terbuka = false;
			await onselesai(id);
		} catch (err) {
			galat = String(err);
		} finally {
			proses = false;
		}
	}
</script>

<dialog
	bind:this={dialog}
	onclose={() => (terbuka = false)}
	aria-labelledby="judul-daftar-baru"
	class="rounded-lg p-5 w-[480px] max-w-[95vw] m-auto text-sm"
>
	<h2 id="judul-daftar-baru" class="text-base font-semibold mb-3">Daftar baru</h2>
	<form onsubmit={simpan} class="flex flex-col gap-3">
		<fieldset class="flex flex-col gap-1">
			<legend class="sr-only">Cara membuat</legend>
			<label class="flex items-center gap-2">
				<input type="radio" bind:group={cara} value="sendiri" /> Tulis atau tempel sendiri
			</label>
			<label class="flex items-center gap-2">
				<input type="radio" bind:group={cara} value="rujukan" onchange={pilihRujukan} />
				Wilayah dari rujukan nasional
			</label>
		</fieldset>
		{#if cara === 'sendiri'}
			<label class="flex flex-col gap-1">
				<span class="font-medium">Nama daftar</span>
				<input bind:value={nama} class="kotak" placeholder="mis. Sekolah" required />
			</label>
			<label class="flex flex-col gap-1">
				<span class="font-medium">Isi, satu nama per baris</span>
				<textarea bind:value={isi} rows="7" class="kotak" required></textarea>
				<span style="color:var(--muted)">Kode bisa ditambahkan nanti lewat Perbarui.</span>
			</label>
		{:else}
			<label class="flex flex-col gap-1">
				<span class="font-medium">Provinsi</span>
				<select bind:value={kodeProv} onchange={gantiProvinsi} class="kotak" required>
					<option value="" disabled>Pilih provinsi</option>
					{#each provinsi as p (p.kode)}<option value={p.kode}>{p.nama}</option>{/each}
				</select>
			</label>
			<label class="flex flex-col gap-1">
				<span class="font-medium">Isi daftar</span>
				<select bind:value={kodeKab} class="kotak" required disabled={kabupaten.length === 0}>
					<option value="" disabled>Pilih isi daftar</option>
					<option value="semua">Semua kabupaten dan kota di provinsi ini</option>
					<optgroup label="Kecamatan dan desa di">
						{#each kabupaten as k (k.kode)}<option value={k.kode}>{k.nama}</option>{/each}
					</optgroup>
				</select>
				{#if terpilih}<span style="color:var(--muted)">{ringkasIsi(terpilih)}</span>{/if}
			</label>
		{/if}
		{#if galat}<p role="alert" style="color:var(--danger)">{galat}</p>{/if}
		<div class="flex justify-end gap-2 mt-1">
			<Button onclick={() => (terbuka = false)}>Batal</Button>
			<Button varian="utama" type="submit" disabled={proses}
				>{proses ? 'Menyimpan…' : 'Buat daftar'}</Button
			>
		</div>
	</form>
</dialog>

<style>
	.kotak {
		width: 100%;
		border: 1px solid var(--border);
		border-radius: 0.25rem;
		padding: 0.375rem 0.5rem;
		background: #fff;
	}
</style>
