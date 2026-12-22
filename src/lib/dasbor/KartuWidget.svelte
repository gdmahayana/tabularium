<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Satu widget Beranda: kartu angka, grafik batang, tren, atau tabel. Status, sumber, dan temuan
     ditampilkan sekali per dataset di Beranda, bukan di setiap widget. -->
<script lang="ts">
	import type { DataWidget } from '#lib/api';
	import GrafikBatang from './GrafikBatang.svelte';
	import GrafikTren from './GrafikTren.svelte';
	import {
		barisTabel,
		kolomBaris,
		formatNilai,
		judulWidget,
		teksPerubahan
	} from '#lib/format-dasbor';

	let {
		w,
		period,
		atur = false,
		onubah,
		onhapus,
		onnaik,
		onturun
	}: {
		w: DataWidget;
		period: string | null;
		atur?: boolean;
		onubah?: () => void;
		onhapus?: () => void;
		onnaik?: () => void;
		onturun?: () => void;
	} = $props();

	const ind = $derived(
		w.indikator[0] ?? {
			id: 0,
			code: '',
			name: 'Indikator tidak ditemukan',
			unit: null,
			measure: null,
			rpjmd: false,
			is_public: true
		}
	);
	const judul = $derived(judulWidget(w, period));
	const nilaiKab = $derived(w.total?.nilai[0] ?? null);
	const perubahan = $derived(
		teksPerubahan(nilaiKab, w.sebelumnya?.nilai[0] ?? null, w.periode_sebelumnya, ind)
	);
</script>

<article
	class="h-full rounded-lg p-4 flex flex-col gap-2 bg-white border"
	style="border-color:var(--border)"
	aria-label={judul}
>
	<header class="flex items-start justify-between gap-2">
		<div class="min-w-0">
			<h3 class="text-sm font-medium leading-snug" style="color:var(--muted)">{judul}</h3>
			{#if w.widget.kind !== 'kartu' && w.widget.kind !== 'tabel' && w.indikator[0]?.unit}
				<div class="text-xs" style="color:var(--muted)">Satuan: {w.indikator[0].unit}</div>
			{/if}
		</div>
		{#if atur}
			<div class="flex gap-1 shrink-0">
				<button type="button" class="ikon" onclick={onnaik} aria-label="Pindah ke atas: {judul}"
					>↑</button
				>
				<button type="button" class="ikon" onclick={onturun} aria-label="Pindah ke bawah: {judul}"
					>↓</button
				>
				<button type="button" class="ikon" onclick={onubah} aria-label="Ubah widget: {judul}"
					>✎</button
				>
				<button
					type="button"
					class="ikon text-red-700"
					onclick={onhapus}
					aria-label="Hapus widget: {judul}">✕</button
				>
			</div>
		{/if}
	</header>

	<div class="flex-1">
		{#if w.belum_dihitung}
			<p class="text-sm py-4" style="color:var(--muted)">
				Belum ada angka untuk {period ?? 'periode ini'}.
			</p>
		{:else if w.widget.kind === 'kartu'}
			<div class="text-3xl font-bold mt-1 tabular-nums">{formatNilai(nilaiKab, ind)}</div>
			{#if perubahan}<div class="text-xs mt-1" style="color:var(--muted)">{perubahan}</div>{/if}
		{:else if w.widget.kind === 'batang'}
			<GrafikBatang
				{judul}
				{ind}
				baris={w.rincian.map((k) => ({ nama: k.name, nilai: k.nilai[0] ?? null }))}
				rujukan={nilaiKab}
				labelRujukan={w.rincian_label === 'kecamatan' ? 'Kabupaten' : (w.total?.name ?? '')}
			/>
		{:else if w.widget.kind === 'tren'}
			<GrafikTren {judul} {ind} titik={w.tren[0] ?? []} aktif={period} />
		{:else}
			<div class="overflow-x-auto rounded border" style="border-color:var(--border)">
				<table class="w-full text-sm">
					<thead style="background:var(--bg)">
						<tr>
							<th scope="col" class="text-left font-medium px-3 py-2">{kolomBaris(w)}</th>
							{#each w.indikator as i (i.id)}
								<th scope="col" class="text-right font-medium px-3 py-2"
									>{i.name}{i.unit ? ` (${i.unit})` : ''}</th
								>
							{/each}
						</tr>
					</thead>
					<tbody>
						{#each barisTabel(w) as b (b.nama)}
							<tr class="border-t" style="border-color:var(--border)">
								<th
									scope="row"
									class="text-left px-3 py-1.5 {b.total ? 'font-semibold' : 'font-normal'}"
									>{b.nama}</th
								>
								{#each b.nilai as v, k (k)}
									<td class="text-right px-3 py-1.5 tabular-nums {b.total ? 'font-semibold' : ''}">
										{formatNilai(v, w.indikator[k] ?? ind, false)}
									</td>
								{/each}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	</div>
</article>

<style>
	.ikon {
		min-width: 28px;
		min-height: 28px;
		border: 1px solid var(--border);
		border-radius: 6px;
		background: #fff;
		font-size: 13px;
	}
	.ikon:hover {
		background: var(--bg);
	}
</style>
