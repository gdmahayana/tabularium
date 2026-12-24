<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Daftar langkah yang belum selesai untuk dataset dan tahun yang sedang dibuka di Beranda.
     Hilang sendiri bila tidak ada yang tersisa; tidak ikut diekspor. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import type { DatasetPeriod, KesiapanDataset, SyaratPeriode } from '#lib/api';
	import DialogStatus from '#lib/DialogStatus.svelte';
	import Button from '#lib/ui/Button.svelte';
	import type { Langkah } from '#lib/status';
	import { tugasPeriode, tujuanTugas } from '#lib/langkah-kerja';

	let {
		ds,
		periode,
		datasets,
		syarat,
		onbuka,
		onberubah
	}: {
		ds: KesiapanDataset;
		periode: string | null;
		datasets: KesiapanDataset[];
		syarat: SyaratPeriode[];
		/** Buka dataset lain pada periode yang perlu dikerjakan. */
		onbuka: (datasetId: number, periode: string | null) => void;
		onberubah: () => void | Promise<void>;
	} = $props();

	const PALING_BANYAK = 4;
	let aksi = $state<{ p: DatasetPeriod; l: Langkah } | null>(null);

	/** Syarat sudah urut dari periode terbaru, jadi yang pertama adalah periode terbaru. */
	const milik = $derived(syarat.filter((s) => s.periode.dataset_id === ds.dataset_id));
	const kini = $derived(milik.find((s) => s.periode.period_value === periode) ?? milik[0] ?? null);
	const tugas = $derived(tugasPeriode(kini, ds.dataset_id));
	const lain = $derived(
		datasets
			.filter((d) => d.dataset_id !== ds.dataset_id)
			.map((d) => {
				const s = syarat.find((x) => x.periode.dataset_id === d.dataset_id) ?? null;
				const n = tugasPeriode(s, d.dataset_id).length;
				return { id: d.dataset_id, nama: d.name, periode: s?.periode.period_value || null, n };
			})
			.filter((d) => d.n > 0)
	);
</script>

{#if tugas.length > 0 || lain.length > 0}
	<section
		aria-labelledby="judul-perlu"
		class="rounded-lg border bg-white overflow-hidden text-sm"
		style="border-color:var(--border)"
	>
		{#if tugas.length > 0}
			<div class="flex flex-wrap items-baseline justify-between gap-2 px-4 py-3">
				<h2 id="judul-perlu" class="text-base font-semibold">Perlu dikerjakan</h2>
				<span style="color:var(--muted)">{tujuanTugas(kini)}</span>
			</div>
			<ol>
				{#each tugas as t, i (t.judul)}
					<li
						class="flex flex-wrap items-center gap-3 px-4 py-2.5 border-t"
						style="border-color:var(--border)"
					>
						<span
							aria-hidden="true"
							class="w-6 h-6 rounded-full shrink-0 flex items-center justify-center text-xs font-semibold {t.siap
								? 'bg-blue-600 text-white'
								: 'bg-gray-100 text-gray-600'}">{i + 1}</span
						>
						<div class="flex-1 min-w-[240px]">
							<div class="font-semibold {t.siap ? '' : 'text-gray-600'}">{t.judul}</div>
							<div style="color:var(--muted)">{t.keterangan}</div>
						</div>
						{#if t.siap}
							<Button
								varian={i === 0 ? 'utama' : 'kedua'}
								onclick={() => {
									if (t.langkah && kini) aksi = { p: kini.periode, l: t.langkah };
									// eslint-disable-next-line svelte/no-navigation-without-resolve
									else if (t.href) goto(t.href);
								}}>{t.tombol}</Button
							>
						{/if}
					</li>
				{/each}
			</ol>
		{:else}
			<h2 id="judul-perlu" class="sr-only">Perlu dikerjakan</h2>
		{/if}
		{#if lain.length > 0}
			<p
				class="px-4 py-2 {tugas.length ? 'border-t' : ''}"
				style="border-color:var(--border);background:var(--bg);color:var(--muted)"
			>
				Dataset lain yang perlu dikerjakan:
				{#each lain.slice(0, PALING_BANYAK) as d, i (d.id)}{i ? ', ' : ''}<button
						type="button"
						class="underline"
						style="color:var(--primary)"
						onclick={() => onbuka(d.id, d.periode)}
						>{d.nama}{d.periode ? ` ${d.periode}` : ''}</button
					>
					({d.n} langkah){/each}{#if lain.length > PALING_BANYAK}, dan
					<a href={resolve('/persetujuan')} class="underline" style="color:var(--primary)"
						>{lain.length - PALING_BANYAK} dataset lain</a
					>{/if}
			</p>
		{/if}
	</section>
{/if}

<DialogStatus bind:aksi nama={ds.name} onselesai={onberubah} />
