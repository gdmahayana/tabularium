<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Ganti nama dan keterangan dataset. Sumber data diubah di tab Metadata. -->
<script lang="ts">
	import { api, type Dataset } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import Isian from '#lib/ui/Isian.svelte';

	let {
		terbuka = $bindable(false),
		dataset,
		ondisimpan
	}: { terbuka?: boolean; dataset: Dataset; ondisimpan: (d: Dataset) => void } = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let isi = $state<Record<'name' | 'description' | 'domain' | 'owner', string | null>>({
		name: '',
		description: null,
		domain: null,
		owner: null
	});
	let proses = $state(false);
	let galat = $state('');

	$effect(() => {
		if (!dialog) return;
		if (terbuka && !dialog.open) {
			const { name, description, domain, owner } = dataset;
			isi = { name, description, domain, owner };
			galat = '';
			dialog.showModal();
		} else if (!terbuka && dialog.open) dialog.close();
	});

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		proses = true;
		galat = '';
		try {
			const teks = (t: string | null) => (t ?? '').trim();
			const baru = await api.dataset.ubah(dataset.id, {
				name: teks(isi.name),
				description: teks(isi.description),
				domain: teks(isi.domain),
				owner: teks(isi.owner)
			});
			terbuka = false;
			ondisimpan(baru);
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
	aria-labelledby="judul-ubah-dataset"
	class="rounded-lg p-5 w-[520px] max-w-[95vw] m-auto text-sm"
>
	<h2 id="judul-ubah-dataset" class="text-base font-semibold mb-3">Ubah nama dan keterangan</h2>
	<form onsubmit={simpan} class="grid grid-cols-2 gap-3">
		<div class="col-span-full"><Isian label="Nama dataset" bind:nilai={isi.name} /></div>
		<Isian label="Deskripsi" panjang bind:nilai={isi.description} />
		<Isian label="Domain" bind:nilai={isi.domain} contoh="mis. pemberdayaan" />
		<Isian label="Penanggung jawab" bind:nilai={isi.owner} contoh="mis. nama bidang atau instansi" />
		{#if galat}<p class="col-span-full" style="color:var(--danger)" role="alert">{galat}</p>{/if}
		<div class="col-span-full flex justify-end gap-2 mt-2">
			<Button onclick={() => (terbuka = false)} disabled={proses}>Batal</Button>
			<Button varian="utama" type="submit" disabled={proses || !isi.name?.trim()}
				>{proses ? 'Menyimpan…' : 'Simpan'}</Button
			>
		</div>
	</form>
</dialog>
