<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Pilih widget yang dipublikasikan. Hanya data berstatus disetujui atau lebih yang bisa dipilih. -->
<script lang="ts">
	import { judulStatistik } from '#lib/format-profil';
	import { profil } from '#lib/profil.svelte';
	import { goto } from '$app/navigation';
	import type { DataBeranda } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import { daerahWidget, judulWidget } from '#lib/format-dasbor';

	let {
		terbuka = $bindable(false),
		data,
		namaDataset = null
	}: { terbuka?: boolean; data: DataBeranda; namaDataset?: string | null } = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let pilihan = $state<number[]>([]);
	let judul = $state('');
	let lampiran = $state(true);

	const daerah = $derived(data.widgets.map(daerahWidget).find((d) => d) ?? null);

	$effect(() => {
		if (!dialog) return;
		if (terbuka && !dialog.open) {
			pilihan = data.widgets.filter((w) => w.boleh_publikasi).map((w) => w.widget.id);
			const nama =
				data.widgets.find((w) => w.boleh_publikasi)?.indikator[0]?.name ?? 'Statistik Sektoral';
			judul =
				`${nama.startsWith('Persentase Desa') || nama.includes('Indeks Desa') ? 'Status Kemajuan dan Kemandirian Desa' : (namaDataset ?? judulStatistik(profil))}${daerah ? ` ${daerah}` : ''} Tahun ${data.period ?? ''}`.replace(
					/\s+/g,
					' '
				);
			dialog.showModal();
		} else if (!terbuka && dialog.open) dialog.close();
	});

	const terkunci = $derived(data.widgets.filter((w) => !w.boleh_publikasi));

	function lanjut() {
		const q = new URLSearchParams({
			periode: data.period ?? '',
			w: pilihan.join(','),
			judul,
			lampiran: lampiran ? '1' : '0'
		});
		terbuka = false;
		goto(`/publikasi?${q}`);
	}
</script>

<dialog
	bind:this={dialog}
	onclose={() => (terbuka = false)}
	aria-labelledby="judul-dlg-ekspor"
	class="rounded-lg p-0 w-[680px] max-w-[95vw] m-auto"
>
	<div class="flex flex-col max-h-[85vh]">
		<div class="px-5 pt-4 pb-3 border-b" style="border-color:var(--border)">
			<h2 id="judul-dlg-ekspor" class="text-base font-semibold">
				Ekspor {namaDataset ?? ''} tahun {data.period}
			</h2>
			<p class="text-sm" style="color:var(--muted)">
				Pilih widget yang ikut dipublikasikan. PDF dan berkas pendamping dibuat di komputer ini,
				tanpa internet.
			</p>
		</div>
		<div class="px-5 py-4 overflow-y-auto flex flex-col gap-4">
			<label class="text-sm flex flex-col gap-1">
				<span class="font-medium">Judul publikasi</span>
				<input
					bind:value={judul}
					class="border rounded px-2 py-1.5"
					style="border-color:var(--border)"
				/>
			</label>
			<fieldset class="border rounded px-3 py-2" style="border-color:var(--border)">
				<legend class="text-sm font-medium px-1">Widget</legend>
				{#each data.widgets as w (w.widget.id)}
					<label
						class="flex items-center gap-3 py-1.5 text-sm border-b last:border-b-0 {w.boleh_publikasi
							? ''
							: 'opacity-60'}"
						style="border-color:var(--bg)"
					>
						<input
							type="checkbox"
							disabled={!w.boleh_publikasi}
							checked={pilihan.includes(w.widget.id)}
							onchange={(e) => {
								const on = (e.currentTarget as HTMLInputElement).checked;
								pilihan = on ? [...pilihan, w.widget.id] : pilihan.filter((x) => x !== w.widget.id);
							}}
						/>
						<span class="flex-1">{judulWidget(w, data.period)}</span>
						<StatusBadge status={w.status} />
					</label>
				{/each}
				<label class="flex items-center gap-3 py-1.5 text-sm">
					<input type="checkbox" bind:checked={lampiran} />
					<span>Lampiran MS-Ind ringkas (konsep, definisi, cara hitung, dasar hukum)</span>
				</label>
			</fieldset>
			{#if terkunci.length > 0}
				<p
					class="text-sm rounded px-3 py-2"
					style="background:#fef2f2;color:#991b1b;border:1px solid #fca5a5"
					role="note"
				>
					{terkunci.length} widget belum bisa diekspor.
					{#if terkunci.some((w) => !w.dibatasi)}
						Catat persetujuan Walidata Pendukung dulu di menu Persetujuan.
					{/if}
					{#if terkunci.some((w) => w.dibatasi)}
						Data berklasifikasi terbatas atau tertutup tidak bisa dipublikasikan.
					{/if}
				</p>
			{/if}
		</div>
		<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
			<Button onclick={() => (terbuka = false)}>Batal</Button>
			<Button varian="utama" disabled={pilihan.length === 0} onclick={lanjut}
				>Lanjut ke pratinjau</Button
			>
		</div>
	</div>
</dialog>
