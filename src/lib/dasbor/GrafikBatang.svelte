<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Grafik batang mendatar per wilayah (SVG murni, bisa diekspor ke PNG tanpa internet). -->
<script lang="ts">
	import type { IndikatorWidget } from '#lib/api';
	import { formatNilai } from '#lib/format-dasbor';

	let {
		baris,
		ind,
		pembanding = null,
		labelUtama = '',
		labelPembanding = '',
		rujukan = null,
		labelRujukan = '',
		lebar = 560,
		judul
	}: {
		baris: { nama: string; nilai: number | null }[];
		ind: Pick<IndikatorWidget, 'measure' | 'unit'>;
		/** Nilai periode lalu per baris (urutan sama), digambar sebagai batang abu tipis. */
		pembanding?: (number | null)[] | null;
		labelUtama?: string;
		labelPembanding?: string;
		/** Garis putus-putus, mis. nilai kabupaten. */
		rujukan?: number | null;
		labelRujukan?: string;
		lebar?: number;
		judul: string;
	} = $props();

	const kiri = 110;
	const kanan = 120;
	const tinggiBaris = $derived(pembanding ? 30 : 26);
	const atas = $derived(pembanding || rujukan !== null ? 24 : 6);
	const tinggi = $derived(atas + baris.length * tinggiBaris + 6);
	const persen = $derived(ind.measure === 'persentase' || ind.unit === 'persen');
	const maks = $derived.by(() => {
		if (persen) return 100;
		const semua = [...baris.map((b) => b.nilai), ...(pembanding ?? []), rujukan].filter(
			(v): v is number => typeof v === 'number' && Number.isFinite(v)
		);
		return Math.max(1, ...semua) * 1.05;
	});
	const skala = (v: number) => Math.max(0, (v / maks) * (lebar - kiri - kanan));
</script>

<svg
	viewBox="0 0 {lebar} {tinggi}"
	width={lebar}
	height={tinggi}
	role="img"
	aria-label={judul}
	style="max-width:100%;height:auto;font-family:Inter, system-ui, sans-serif"
	xmlns="http://www.w3.org/2000/svg"
>
	<rect x="0" y="0" width={lebar} height={tinggi} fill="#ffffff" />
	{#if pembanding}
		<g font-size="11" fill="#374151">
			<rect x={kiri} y="6" width="12" height="8" fill="#9ca3af" />
			<text x={kiri + 16} y="14">{labelPembanding}</text>
			<rect x={kiri + 70} y="6" width="12" height="8" fill="#1d4ed8" />
			<text x={kiri + 86} y="14">{labelUtama}</text>
		</g>
	{:else if rujukan !== null}
		<g font-size="11" fill="#374151">
			<line
				x1={kiri}
				y1="10"
				x2={kiri + 16}
				y2="10"
				stroke="#111827"
				stroke-width="2"
				stroke-dasharray="3 2"
			/>
			<text x={kiri + 20} y="14">{labelRujukan} {formatNilai(rujukan, ind)}</text>
		</g>
	{/if}
	{#each baris as b, i (b.nama)}
		{@const y = atas + i * tinggiBaris}
		<text x={kiri - 8} y={y + tinggiBaris / 2 + 4} text-anchor="end" font-size="12" fill="#374151"
			>{b.nama}</text
		>
		{#if pembanding}
			{@const p = pembanding[i] ?? null}
			<rect x={kiri} y={y + 3} width={p === null ? 0 : skala(p)} height="9" fill="#9ca3af" />
			<text x={kiri + (p === null ? 0 : skala(p)) + 5} y={y + 11} font-size="11" fill="#4b5563"
				>{formatNilai(p, ind, false)}</text
			>
			<rect
				x={kiri}
				y={y + 14}
				width={b.nilai === null ? 0 : skala(b.nilai)}
				height="11"
				fill="#1d4ed8"
			/>
			<text
				x={kiri + (b.nilai === null ? 0 : skala(b.nilai)) + 5}
				y={y + 24}
				font-size="12"
				font-weight="600"
				fill="#111827">{formatNilai(b.nilai, ind, false)}</text
			>
		{:else}
			<rect
				x={kiri}
				y={y + 4}
				width={lebar - kiri - kanan}
				height={tinggiBaris - 8}
				fill="#f3f4f6"
				rx="3"
			/>
			<rect
				x={kiri}
				y={y + 4}
				width={b.nilai === null ? 0 : skala(b.nilai)}
				height={tinggiBaris - 8}
				fill="#2563eb"
				rx="3"
			/>
			<text x={lebar - kanan + 8} y={y + tinggiBaris / 2 + 4} font-size="12" fill="#111827"
				>{formatNilai(b.nilai, ind, false)}</text
			>
		{/if}
	{/each}
	{#if rujukan !== null && !pembanding}
		<line
			x1={kiri + skala(rujukan)}
			y1={atas - 2}
			x2={kiri + skala(rujukan)}
			y2={tinggi - 2}
			stroke="#111827"
			stroke-width="2"
			stroke-dasharray="4 3"
		/>
	{/if}
</svg>
