<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Garis tren nilai kabupaten antarperiode (SVG murni). -->
<script lang="ts">
	import type { IndikatorWidget } from '#lib/api';
	import { formatNilai } from '#lib/format-dasbor';

	let {
		titik,
		ind,
		aktif = null,
		lebar = 520,
		tinggi = 220,
		judul
	}: {
		titik: { period: string; nilai: number | null }[];
		ind: Pick<IndikatorWidget, 'measure' | 'unit'>;
		aktif?: string | null;
		lebar?: number;
		tinggi?: number;
		judul: string;
	} = $props();

	const kiri = 44;
	const kanan = 24;
	const atas = 24;
	const bawah = 30;
	const persen = $derived(ind.measure === 'persentase' || ind.unit === 'persen');
	const ada = $derived(
		titik.filter((t): t is { period: string; nilai: number } => t.nilai !== null)
	);
	const rentang = $derived.by(() => {
		if (persen) return [0, 100] as const;
		const v = ada.map((t) => t.nilai);
		if (v.length === 0) return [0, 1] as const;
		const lo = Math.min(0, ...v);
		const hi = Math.max(...v);
		return [lo, hi === lo ? lo + 1 : hi * 1.1] as const;
	});
	const x = (i: number) =>
		titik.length <= 1
			? (kiri + lebar - kanan) / 2
			: kiri + ((lebar - kiri - kanan) * i) / (titik.length - 1);
	const y = (v: number) =>
		atas + (tinggi - atas - bawah) * (1 - (v - rentang[0]) / (rentang[1] - rentang[0]));
	const garis = $derived(
		titik
			.map((t, i) => (t.nilai === null ? null : `${x(i)},${y(t.nilai)}`))
			.filter(Boolean)
			.join(' ')
	);
	const label = (v: number) =>
		new Intl.NumberFormat('id-ID', { maximumFractionDigits: 1 }).format(v);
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
	<g font-size="11" fill="#6b7280">
		{#each [rentang[0], (rentang[0] + rentang[1]) / 2, rentang[1]] as v (v)}
			<line
				x1={kiri}
				y1={y(v)}
				x2={lebar - kanan}
				y2={y(v)}
				stroke={v === rentang[0] ? '#9ca3af' : '#e5e7eb'}
			/>
			<text x={kiri - 6} y={y(v) + 4} text-anchor="end">{label(v)}</text>
		{/each}
		{#each titik as t, i (t.period)}
			<text
				x={x(i)}
				y={tinggi - 10}
				text-anchor="middle"
				font-weight={t.period === aktif ? '700' : '400'}>{t.period}</text
			>
		{/each}
	</g>
	{#if garis}
		<polyline points={garis} fill="none" stroke="#2563eb" stroke-width="2.5" />
	{/if}
	{#each titik as t, i (t.period)}
		{#if t.nilai !== null}
			<circle
				cx={x(i)}
				cy={y(t.nilai)}
				r={t.period === aktif ? 6 : 4.5}
				fill="#2563eb"
				stroke="#ffffff"
				stroke-width="1.5"
			/>
			<text
				x={x(i)}
				y={y(t.nilai) - 10}
				text-anchor="middle"
				font-size="12"
				font-weight="600"
				fill="#111827">{formatNilai(t.nilai, ind, false)}</text
			>
		{/if}
	{/each}
	{#if ada.length === 0}
		<text x={lebar / 2} y={tinggi / 2} text-anchor="middle" font-size="12" fill="#6b7280"
			>Belum ada nilai</text
		>
	{/if}
</svg>
