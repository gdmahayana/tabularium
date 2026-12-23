<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Peringatan sebelum cara hitung indikator diganti: tahun mana yang hasilnya ikut berubah
     (docs/spec/indikator-lintas-dataset.md). -->
<script lang="ts">
	import type { DampakIndikator } from '#lib/api';
	import { formatNilai } from '#lib/format-dasbor';
	import { peringatanDampak } from '#lib/format-indikator';
	import { label } from '#lib/labels';
	import Button from '#lib/ui/Button.svelte';

	let {
		dampak = $bindable(null),
		measure,
		unit,
		onsimpan
	}: {
		/** Terbuka selama tidak null. */
		dampak?: DampakIndikator | null;
		measure: string | null;
		unit: string | null;
		onsimpan: (alasan: string) => Promise<void>;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let alasan = $state('');
	let proses = $state(false);
	let galat = $state('');
	const peringatan = $derived(peringatanDampak(dampak?.periode ?? []));

	$effect(() => {
		if (!dialog) return;
		if (dampak && !dialog.open) {
			alasan = galat = '';
			dialog.showModal();
		} else if (!dampak && dialog.open) dialog.close();
	});

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		proses = true;
		galat = '';
		try {
			await onsimpan(alasan.trim());
			dampak = null;
		} catch (err) {
			galat = String(err);
		} finally {
			proses = false;
		}
	}
</script>

<dialog
	bind:this={dialog}
	onclose={() => (dampak = null)}
	aria-labelledby="judul-dampak"
	class="rounded-lg p-0 w-[600px] max-w-[95vw] m-auto"
>
	{#if dampak}
		<form onsubmit={simpan} class="flex flex-col max-h-[85vh] text-sm">
			<h2 id="judul-dampak" class="text-base font-semibold px-5 pt-4 pb-3">
				Ganti cara hitung indikator?
			</h2>
			<div class="px-5 pb-4 overflow-y-auto flex flex-col gap-4">
				{#if dampak.periode.length === 0}
					<p>Tidak ada hasil yang berubah. Cara hitung yang lama tetap dicatat di riwayat.</p>
				{:else}
					<p>
						Cara hitung berlaku untuk semua periode, jadi hasil berikut ikut berubah. Rumus dan
						hasil lamanya dicatat di riwayat.
					</p>
					<div
						class="border rounded overflow-auto max-h-64 shrink-0"
						style="border-color:var(--border)"
					>
						<table class="w-full">
							<thead class="sticky top-0" style="background:var(--bg)">
								<tr class="text-left">
									<th scope="col" class="px-3 py-1.5 font-medium">Periode</th>
									<th scope="col" class="px-3 py-1.5 font-medium text-right">Lama</th>
									<th scope="col" class="px-3 py-1.5 font-medium text-right">Baru</th>
									<th scope="col" class="px-3 py-1.5 font-medium">Status data</th>
								</tr>
							</thead>
							<tbody>
								{#each dampak.periode as p (p.period)}
									<tr class="border-t" style="border-color:var(--border)">
										<td class="px-3 py-1.5">{p.period}</td>
										<td class="px-3 py-1.5 text-right tabular-nums" style="color:var(--muted)"
											>{p.lama === null ? 'kosong' : formatNilai(p.lama, { measure, unit })}</td
										>
										<td class="px-3 py-1.5 text-right tabular-nums font-medium"
											>{p.baru === null ? 'kosong' : formatNilai(p.baru, { measure, unit })}
											{#if p.lama === p.baru}<span
													class="block text-xs font-normal"
													style="color:var(--muted)">{p.berubah} rincian berubah</span
												>{/if}</td
										>
										<td class="px-3 py-1.5"
											>{p.status ? label('status_dataset', p.status) : 'Belum ada data'}</td
										>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
					{#each peringatan as t (t)}
						<p class="rounded px-3 py-2" style="background:#fffbeb;color:#92400e">{t}</p>
					{/each}
				{/if}
				<label class="flex flex-col gap-1">
					<span class="font-medium">Alasan perubahan</span>
					<textarea
						required
						rows="2"
						bind:value={alasan}
						placeholder="mis. menyesuaikan pedoman penghitungan terbaru"
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"></textarea>
				</label>
				{#if galat}<p role="alert" style="color:var(--danger)">{galat}</p>{/if}
			</div>
			<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
				<Button onclick={() => (dampak = null)} disabled={proses}>Kembali</Button>
				<Button varian="utama" type="submit" disabled={proses || !alasan.trim()}
					>{proses ? 'Menyimpan…' : 'Ganti cara hitung'}</Button
				>
			</div>
		</form>
	{/if}
</dialog>
