<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Ubah metadata satu variabel (MS-Var). Isian yang jarang dipakai dilipat. -->
<script lang="ts">
	import { api, type MetadataVariabel } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import Isian from '#lib/ui/Isian.svelte';
	import { rapikan } from '#lib/format-metadata';

	let {
		variabel = $bindable(),
		ondisimpan
	}: { variabel: MetadataVariabel | null; ondisimpan: () => void | Promise<void> } = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let galat = $state('');
	let proses = $state(false);

	$effect(() => {
		if (!dialog) return;
		if (variabel && !dialog.open) {
			galat = '';
			dialog.showModal();
		} else if (!variabel && dialog.open) dialog.close();
	});

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		if (!variabel) return;
		proses = true;
		galat = '';
		try {
			await api.metadata.simpanVariabel(rapikan(variabel));
			variabel = null;
			await ondisimpan();
		} catch (err) {
			galat = String(err);
		} finally {
			proses = false;
		}
	}
</script>

<dialog
	bind:this={dialog}
	aria-labelledby="judul-dlg-variabel"
	class="rounded-lg p-0 w-[600px] max-w-[95vw] m-auto"
	onclose={() => (variabel = null)}
>
	{#if variabel}
		<form onsubmit={simpan} class="flex flex-col">
			<h2
				id="judul-dlg-variabel"
				class="px-5 py-3 border-b font-semibold"
				style="border-color:var(--border)"
			>
				Ubah variabel
			</h2>
			<div class="px-5 py-4 grid grid-cols-2 gap-4">
				<Isian label="Nama" wajib bind:nilai={variabel.name} />
				<Isian
					label="Satuan"
					wajib={['integer', 'decimal'].includes(variabel.data_type)}
					bind:nilai={variabel.unit}
					contoh="mis. orang, desa, rupiah"
				/>
				<Isian label="Konsep" wajib panjang bind:nilai={variabel.concept} />
				<Isian label="Definisi" wajib panjang bind:nilai={variabel.definition} />
				<details class="col-span-full">
					<summary class="cursor-pointer text-sm" style="color:var(--primary)"
						>Rincian lain (opsional)</summary
					>
					<div class="grid grid-cols-2 gap-4 mt-3">
						<Isian label="Alias" bind:nilai={variabel.alias} contoh={variabel.code} />
						<Isian
							label="Referensi waktu"
							bind:nilai={variabel.time_ref}
							contoh="Mengikuti periode data"
						/>
						<Isian
							label="Referensi pemilihan"
							bind:nilai={variabel.selection_ref}
							contoh="Mengikuti sumber dataset"
						/>
						<Isian
							label="Klasifikasi isian"
							bind:nilai={variabel.value_domain}
							contoh="mis. 1 = Aktif, 2 = Tidak aktif"
						/>
						<Isian label="Kalimat pertanyaan" panjang bind:nilai={variabel.question_text} />
						<label class="flex items-center gap-2 text-sm col-span-full">
							<input type="checkbox" bind:checked={variabel.is_public} /> Dapat diakses umum
						</label>
					</div>
				</details>
				{#if galat}<p class="col-span-full text-sm text-red-700" role="alert">{galat}</p>{/if}
			</div>
			<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
				<Button onclick={() => (variabel = null)}>Batal</Button>
				<Button varian="utama" type="submit" disabled={proses}
					>{proses ? 'Menyimpan…' : 'Simpan'}</Button
				>
			</div>
		</form>
	{/if}
</dialog>
