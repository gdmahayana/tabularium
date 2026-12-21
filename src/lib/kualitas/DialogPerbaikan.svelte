<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Tinjau nilai lama dan baru, isi alasan, lalu simpan. Dipakai tab Perbaiki data dan Impor. -->
<script lang="ts">
	import { api } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import { akibatPerbaikan, tampilNilai, type Perubahan } from '#lib/format-kualitas';

	let {
		terbuka = $bindable(false),
		datasetId,
		periode,
		status,
		perubahan,
		onselesai
	}: {
		terbuka?: boolean;
		datasetId: number;
		periode: string;
		status: string;
		perubahan: Perubahan[];
		onselesai: (diubah: number) => void | Promise<void>;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let alasan = $state('');
	let bukti = $state('');
	let galat = $state('');
	let proses = $state(false);
	const akibat = $derived(akibatPerbaikan(status));

	$effect(() => {
		if (!dialog) return;
		if (terbuka && !dialog.open) {
			galat = '';
			dialog.showModal();
		} else if (!terbuka && dialog.open) dialog.close();
	});

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		proses = true;
		galat = '';
		try {
			const h = await api.perbaikan.simpan({
				dataset_id: datasetId,
				period_value: periode,
				reason: alasan,
				evidence_ref: bukti.trim() || null,
				items: perubahan.map((p) => p.item),
				buka_revisi: akibat !== null
			});
			terbuka = false;
			alasan = '';
			bukti = '';
			await onselesai(h.diubah);
		} catch (err) {
			galat = String(err);
		} finally {
			proses = false;
		}
	}
</script>

<dialog
	bind:this={dialog}
	aria-labelledby="judul-dlg-perbaikan"
	class="rounded-lg p-0 w-[640px] max-w-[95vw] m-auto backdrop:bg-gray-900/40"
	onclose={() => (terbuka = false)}
>
	<form class="flex flex-col max-h-[85vh]" onsubmit={simpan}>
		<h2
			id="judul-dlg-perbaikan"
			class="px-5 pt-4 pb-3 border-b text-base font-semibold"
			style="border-color:var(--border)"
		>
			Simpan {perubahan.length} perbaikan
		</h2>
		<div class="px-5 py-4 flex flex-col gap-4 text-sm overflow-y-auto">
			<div
				class="border rounded overflow-auto max-h-56 shrink-0"
				style="border-color:var(--border)"
			>
				<table class="w-full">
					<thead class="sticky top-0" style="background:var(--bg)">
						<tr class="text-left">
							<th scope="col" class="px-3 py-1.5 font-medium">Wilayah</th>
							<th scope="col" class="px-3 py-1.5 font-medium">Variabel</th>
							<th scope="col" class="px-3 py-1.5 font-medium">Lama</th>
							<th scope="col" class="px-3 py-1.5 font-medium">Baru</th>
						</tr>
					</thead>
					<tbody>
						{#each perubahan as p (`${p.item.unit_id}:${p.item.variable_id}`)}
							<tr class="border-t" style="border-color:var(--border)">
								<td class="px-3 py-1.5">{p.unit_name}</td>
								<td class="px-3 py-1.5">{p.variable_name}</td>
								<td class="px-3 py-1.5" style="color:var(--muted)">{p.lama}</td>
								<td class="px-3 py-1.5 font-medium"
									>{tampilNilai(p.item.value_status, p.item.value_num ?? p.item.value_text)}</td
								>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
			{#if akibat}
				<p class="rounded px-3 py-2" style="background:#fffbeb;color:#92400e">{akibat}</p>
			{/if}
			<label class="flex flex-col gap-1">
				<span class="font-medium">Alasan perbaikan</span>
				<textarea
					required
					rows="2"
					bind:value={alasan}
					placeholder="mis. salah ketik, sudah dicocokkan dengan laporan desa"
					class="border rounded px-2 py-1.5"
					style="border-color:var(--border)"></textarea>
			</label>
			<label class="flex flex-col gap-1">
				<span class="font-medium"
					>Rujukan bukti <span class="font-normal" style="color:var(--muted)">(boleh kosong)</span
					></span
				>
				<input
					bind:value={bukti}
					placeholder="mis. nomor surat atau nama berkas"
					class="border rounded px-2 py-1.5"
					style="border-color:var(--border)"
				/>
			</label>
			{#if galat}<p class="text-red-700" role="alert">{galat}</p>{/if}
		</div>
		<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
			<Button onclick={() => (terbuka = false)} disabled={proses}>Batal</Button>
			<Button varian="utama" type="submit" disabled={proses || perubahan.length === 0}
				>{proses ? 'Menyimpan…' : akibat ? 'Buka revisi dan simpan' : 'Simpan perbaikan'}</Button
			>
		</div>
	</form>
</dialog>
