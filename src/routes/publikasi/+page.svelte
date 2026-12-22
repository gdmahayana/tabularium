<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!--
  Pratinjau publikasi website DPMD: tata letak cetak A4 dengan kop, untuk disimpan sebagai PDF
  lewat jendela cetak, plus berkas pendamping (Excel, CSV, PNG, tabel HTML).
  Hanya widget yang datanya disetujui Walidata Pendukung atau lebih yang ditampilkan (KF-05).
-->
<script lang="ts">
	import { onMount, tick } from 'svelte';
	import { page } from '$app/state';
	import { open } from '@tauri-apps/plugin-dialog';
	import {
		api,
		type DataBeranda,
		type DataWidget,
		type Indicator,
		type IndicatorMetadata
	} from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import GrafikBatang from '#lib/dasbor/GrafikBatang.svelte';
	import GrafikTren from '#lib/dasbor/GrafikTren.svelte';
	import {
		barisTabel,
		kolomBaris,
		csvWidget,
		formatNilai,
		htmlWidget,
		judulWidget,
		lembarWidget,
		namaBerkas,
		teksPerubahan
	} from '#lib/format-dasbor';
	import { label } from '#lib/labels';
	import { svgKePng } from '#lib/png';
	import { bacaKop, simpanKop, KOP_BAWAAN, type Kop } from '#lib/kop';

	const q = page.url.searchParams;
	const periode = q.get('periode') ?? '';
	const ids = (q.get('w') ?? '')
		.split(',')
		.map(Number)
		.filter((n) => n > 0);
	let judul = $state(q.get('judul') ?? 'Statistik Sektoral DPMD');
	const lampiran = q.get('lampiran') !== '0';

	let data = $state<DataBeranda | null>(null);
	let galat = $state('');
	let pesan = $state('');
	let proses = $state(false);
	let kop = $state<Kop>({ ...KOP_BAWAAN });
	let meta = $state<{ ind: Indicator; ms: IndicatorMetadata | null }[]>([]);
	let opsi = $state({ xlsx: true, csv: true, png: true, html: true });

	const tanggal = new Intl.DateTimeFormat('id-ID', { dateStyle: 'long' }).format(new Date());

	const widgets = $derived(
		(data?.widgets ?? [])
			.filter((w) => ids.includes(w.widget.id) && w.boleh_publikasi)
			.sort((a, b) => ids.indexOf(a.widget.id) - ids.indexOf(b.widget.id))
	);
	const ditolak = $derived(
		(data?.widgets ?? []).filter((w) => ids.includes(w.widget.id) && !w.boleh_publikasi)
	);
	/** Lebar grafik (px) per ukuran widget di kertas A4: isi 682px, kisi 4 kolom, jarak 10px. */
	const LEBAR_SEL: Record<string, number> = { kecil: 160, sedang: 336, lebar: 682 };
	const adaWilayah = $derived(widgets.some((w) => w.rincian_label === 'kecamatan'));
	const lain = $derived(widgets.filter((w) => w.widget.kind !== 'kartu'));
	const sumber = $derived([...new Set(widgets.flatMap((w) => w.sumber))]);
	const status = $derived([...new Set(widgets.map((w) => label('status_dataset', w.status)))]);
	const pembanding = $derived(
		widgets.find((w) => w.periode_sebelumnya)?.periode_sebelumnya ?? null
	);

	/** Nomor gambar dan tabel berurutan. */
	const nomor = $derived.by(() => {
		let g = 0;
		let t = 0;
		const m: Record<number, string> = {};
		for (const w of lain)
			m[w.widget.id] = w.widget.kind === 'tabel' ? `Tabel ${++t}` : `Gambar ${++g}`;
		return m;
	});

	onMount(async () => {
		kop = bacaKop();
		try {
			data = await api.beranda.data(periode);
			if (lampiran) {
				const unik = [...new Set(widgets.flatMap((w) => w.indikator.map((i) => i.id)))];
				meta = await Promise.all(
					unik.map(async (id) => ({
						ind: await api.indicator.ambil(id),
						ms: await api.indicator.metadata(id)
					}))
				);
			}
		} catch (e) {
			galat = String(e);
		}
	});

	function gantiLogo(e: Event) {
		const f = (e.currentTarget as HTMLInputElement).files?.[0];
		if (!f) return;
		const r = new FileReader();
		r.onload = () => {
			kop.logo = String(r.result);
			simpanKop(kop);
		};
		r.readAsDataURL(f);
	}

	function kartuTeks(w: DataWidget) {
		const ind = w.indikator[0] ?? { measure: null, unit: null };
		return {
			nilai: formatNilai(w.total?.nilai[0] ?? null, ind),
			ubah: teksPerubahan(
				w.total?.nilai[0] ?? null,
				w.sebelumnya?.nilai[0] ?? null,
				w.periode_sebelumnya,
				ind
			)
		};
	}

	async function simpanBerkas() {
		galat = '';
		pesan = '';
		const folder = await open({ directory: true, title: 'Pilih folder untuk berkas website' });
		if (typeof folder !== 'string') return;
		proses = true;
		try {
			await tick();
			const berkas: { nama: string; teks?: string; bytes?: number[] }[] = [];
			const bagian: string[] = [];
			for (const [i, w] of widgets.entries()) {
				const dasar = `${String(i + 1).padStart(2, '0')}-${namaBerkas(judulWidget(w, periode))}`;
				if (opsi.csv) berkas.push({ nama: `${dasar}.csv`, teks: '\ufeff' + csvWidget(w, periode) });
				const tabel = htmlWidget(w, periode);
				if (opsi.html) berkas.push({ nama: `${dasar}.html`, teks: tabel });
				let gambar = '';
				if (opsi.png && (w.widget.kind === 'batang' || w.widget.kind === 'tren')) {
					const svg = document.querySelector<SVGSVGElement>(`[data-widget="${w.widget.id}"] svg`);
					if (svg) {
						berkas.push({
							nama: `${dasar}.png`,
							bytes: await svgKePng(
								svg,
								Math.max(2, 1360 / (Number(svg.getAttribute('width')) || 680))
							)
						});
						gambar = `<img src="${dasar}.png" alt="${judulWidget(w, periode).replaceAll('"', '&quot;')}" style="max-width:100%">`;
					}
				}
				bagian.push(`<section>\n${gambar}\n${tabel}\n</section>`);
			}
			if (opsi.html) {
				berkas.push({
					nama: 'publikasi.html',
					teks: `<!doctype html>\n<html lang="id"><head><meta charset="utf-8"><title>${judul.replaceAll('<', '&lt;')}</title></head>\n<body style="font-family:sans-serif;max-width:960px;margin:24px auto">\n<h1>${judul.replaceAll('<', '&lt;')}</h1>\n<p>${kop.penerbit.replaceAll('<', '&lt;')} · Status data: ${status.join(', ')} · Diterbitkan ${tanggal}</p>\n${bagian.join('\n')}\n</body></html>\n`
				});
			}
			const xlsx = opsi.xlsx
				? { nama: 'tabel.xlsx', lembar: widgets.map((w, i) => lembarWidget(w, periode, i + 1)) }
				: null;
			const lokasi = await api.publikasi.tulis(
				folder,
				`publikasi-${periode}-${namaBerkas(judul).slice(0, 40)}`,
				periode,
				widgets.map((w) => w.widget.id),
				berkas,
				xlsx
			);
			pesan = `Berkas website tersimpan di ${lokasi}`;
		} catch (e) {
			galat = String(e);
		} finally {
			proses = false;
		}
	}
</script>

<div class="layar p-6 flex flex-col gap-4 items-center">
	<div class="alat w-full max-w-[794px] flex flex-col gap-3">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<a href="/" class="text-sm hover:underline" style="color:var(--muted)">← Beranda</a>
			<div class="flex flex-wrap gap-2">
				<Button onclick={simpanBerkas} disabled={proses || widgets.length === 0}
					>{proses ? 'Menyimpan…' : 'Simpan berkas website'}</Button
				>
				<Button varian="utama" disabled={widgets.length === 0} onclick={() => window.print()}
					>Cetak / simpan PDF</Button
				>
			</div>
		</div>
		<p class="text-xs" style="color:var(--muted)">
			“Cetak / simpan PDF” membuka jendela cetak; pilih “Simpan sebagai PDF” (Save as PDF / Print to
			File), ukuran kertas A4.
		</p>
		<fieldset class="flex flex-wrap gap-4 text-sm">
			<legend class="sr-only">Berkas pendamping</legend>
			<label class="flex items-center gap-1.5"
				><input type="checkbox" bind:checked={opsi.xlsx} /> Excel (.xlsx)</label
			>
			<label class="flex items-center gap-1.5"
				><input type="checkbox" bind:checked={opsi.csv} /> CSV</label
			>
			<label class="flex items-center gap-1.5"
				><input type="checkbox" bind:checked={opsi.png} /> Grafik PNG</label
			>
			<label class="flex items-center gap-1.5"
				><input type="checkbox" bind:checked={opsi.html} /> Tabel HTML siap tempel</label
			>
		</fieldset>
		<details class="text-sm rounded border bg-white px-3 py-2" style="border-color:var(--border)">
			<summary class="cursor-pointer font-medium">Kop dan judul</summary>
			<div class="grid grid-cols-2 gap-3 mt-3">
				<label class="col-span-2 flex flex-col gap-1"
					><span class="text-xs font-medium">Judul publikasi</span>
					<input
						bind:value={judul}
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"
					/></label
				>
				<label class="flex flex-col gap-1"
					><span class="text-xs font-medium">Baris kop 1</span>
					<input
						bind:value={kop.baris1}
						onchange={() => simpanKop(kop)}
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"
					/></label
				>
				<label class="flex flex-col gap-1"
					><span class="text-xs font-medium">Baris kop 2</span>
					<input
						bind:value={kop.baris2}
						onchange={() => simpanKop(kop)}
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"
					/></label
				>
				<label class="col-span-2 flex flex-col gap-1"
					><span class="text-xs font-medium">Alamat, telepon, website</span>
					<input
						bind:value={kop.alamat}
						onchange={() => simpanKop(kop)}
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"
					/></label
				>
				<label class="flex flex-col gap-1"
					><span class="text-xs font-medium">Penerbit (catatan kaki)</span>
					<input
						bind:value={kop.penerbit}
						onchange={() => simpanKop(kop)}
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"
					/></label
				>
				<label class="flex flex-col gap-1"
					><span class="text-xs font-medium">Logo (PNG/JPG)</span>
					<input type="file" accept="image/png,image/jpeg" onchange={gantiLogo} /></label
				>
			</div>
		</details>
		{#if pesan}<p class="text-sm" style="color:var(--success)" role="status">{pesan}</p>{/if}
		{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
		{#if ditolak.length > 0}
			<p class="text-sm text-red-700" role="alert">
				{ditolak.length} widget dilewati karena datanya belum disetujui Walidata Pendukung.
			</p>
		{/if}
	</div>

	{#if data}
		<article class="kertas bg-white" aria-label="Pratinjau publikasi">
			<header class="kop">
				{#if kop.logo}<img src={kop.logo} alt="Logo" class="logo" />{:else}<div
						class="logo"
					></div>{/if}
				<div class="kop-teks">
					<div class="b1">{kop.baris1}</div>
					<div class="b2">{kop.baris2}</div>
					{#if kop.alamat}<div class="b3">{kop.alamat}</div>{/if}
				</div>
				<div class="logo"></div>
			</header>

			<div class="eyebrow">Statistik Sektoral</div>
			<h1>{judul}</h1>
			<p class="sub">
				Periode data: {periode}{pembanding ? `, dibandingkan ${pembanding}` : ''}{adaWilayah
					? ` · Wilayah: Kabupaten ${data.kabupaten ?? ''}`
					: ''}
			</p>

			<!-- Susunan sama dengan Beranda: kisi 4 kolom, ukuran widget = lebar sel. -->
			<div class="tata">
				{#each widgets as w (w.widget.id)}
					{@const ind = w.indikator[0] ?? { measure: null, unit: null }}
					{#if w.widget.kind === 'kartu'}
						{@const t = kartuTeks(w)}
						<div class="sel kartu u-{w.widget.size}">
							<div class="k-judul">{judulWidget(w, periode)}</div>
							<div class="k-nilai">{t.nilai}</div>
							{#if t.ubah}<div class="k-ubah">{t.ubah}</div>{/if}
						</div>
					{:else}
						<section class="sel blok u-{w.widget.size}" data-widget={w.widget.id}>
							<h2>{nomor[w.widget.id]}. {judulWidget(w, periode)}</h2>
							{#if w.widget.kind === 'batang'}
								<GrafikBatang
									judul={judulWidget(w, periode)}
									{ind}
									baris={w.rincian.map((k) => ({ nama: k.name, nilai: k.nilai[0] ?? null }))}
									rujukan={w.total?.nilai[0] ?? null}
									labelRujukan={w.rincian_label === 'kecamatan'
										? 'Kabupaten'
										: (w.total?.name ?? '')}
									lebar={LEBAR_SEL[w.widget.size] ?? 680}
								/>
							{:else if w.widget.kind === 'tren'}
								<GrafikTren
									judul={judulWidget(w, periode)}
									{ind}
									titik={w.tren[0] ?? []}
									aktif={periode}
									lebar={LEBAR_SEL[w.widget.size] ?? 680}
									tinggi={w.widget.size === 'lebar' ? 240 : 220}
								/>
							{:else}
								<table class="tbl">
									<thead>
										<tr>
											<th scope="col" class="kiri">{kolomBaris(w)}</th>
											{#each w.indikator as i (i.id)}<th scope="col"
													>{i.name}{i.unit ? ` (${i.unit})` : ''}</th
												>{/each}
										</tr>
									</thead>
									<tbody>
										{#each barisTabel(w) as b, n (n)}
											<tr class={b.total ? 'total' : ''}>
												<th scope="row" class="kiri">{b.nama}</th>
												{#each b.nilai as v, k (k)}<td
														>{formatNilai(v, w.indikator[k] ?? ind, false)}</td
													>{/each}
											</tr>
										{/each}
									</tbody>
								</table>
							{/if}
						</section>
					{/if}
				{/each}
			</div>

			<footer class="kaki">
				<div>Sumber: {sumber.join('; ')}, diolah {kop.penerbit}.</div>
				<div>Status data: {status.join(', ')} · Diterbitkan {tanggal}</div>
			</footer>

			{#if lampiran && meta.length > 0}
				<section class="lampiran">
					<h2 class="lampiran-judul">Lampiran. Metadata indikator (MS-Ind ringkas)</h2>
					{#each meta as { ind, ms }, n (ind.id)}
						<h3>{n + 1}. {ind.name}</h3>
						<table class="ms">
							<tbody>
								<tr><th scope="row">Konsep</th><td>{ms?.concept ?? '—'}</td></tr>
								<tr><th scope="row">Definisi</th><td>{ind.definition ?? '—'}</td></tr>
								<tr><th scope="row">Cara hitung</th><td>{ms?.method_text ?? ind.formula}</td></tr>
								<tr
									><th scope="row">Satuan dan ukuran</th><td
										>{ind.unit ?? '—'}{ms?.measure ? ` · ${ms.measure.replace('_', '-')}` : ''}</td
									></tr
								>
								<tr><th scope="row">Interpretasi</th><td>{ind.interpretation ?? '—'}</td></tr>
								<tr
									><th scope="row">Tingkat penyajian</th><td
										>{ms?.presentation_classification ?? '—'}</td
									></tr
								>
								<tr><th scope="row">Dasar hukum</th><td>{ms?.legal_basis ?? '—'}</td></tr>
							</tbody>
						</table>
					{/each}
				</section>
			{/if}
		</article>
	{/if}
</div>

<style>
	.layar {
		background: #e5e7eb;
		min-height: 100%;
	}
	.kertas {
		width: 794px;
		box-sizing: border-box;
		padding: 44px 56px 36px;
		box-shadow: 0 2px 12px rgba(0, 0, 0, 0.15);
		color: #111827;
		font-family: Inter, system-ui, sans-serif;
		font-size: 12px;
	}
	.kop {
		display: flex;
		align-items: center;
		gap: 16px;
		padding-bottom: 10px;
		border-bottom: 3px double #111827;
		margin-bottom: 14px;
	}
	.logo {
		width: 64px;
		height: 72px;
		object-fit: contain;
		flex: none;
	}
	.kop-teks {
		flex: 1;
		text-align: center;
	}
	.b1 {
		font-size: 14px;
		font-weight: 600;
		letter-spacing: 0.04em;
	}
	.b2 {
		font-size: 17px;
		font-weight: 700;
	}
	.b3 {
		font-size: 12px;
		color: #374151;
	}
	.eyebrow {
		font-size: 12px;
		font-weight: 600;
		color: #1d4ed8;
		letter-spacing: 0.06em;
		text-transform: uppercase;
	}
	h1 {
		font-size: 20px;
		font-weight: 700;
		line-height: 1.3;
		margin: 2px 0 4px;
	}
	.sub {
		color: #374151;
		margin-bottom: 14px;
	}
	.tata {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: 10px;
		margin-bottom: 14px;
		align-items: start;
	}
	.sel {
		break-inside: avoid;
		min-width: 0;
	}
	.u-kecil {
		grid-column: span 1;
	}
	.u-sedang {
		grid-column: span 2;
	}
	.u-lebar {
		grid-column: span 4;
	}
	.kartu {
		border: 1px solid #d1d5db;
		border-radius: 6px;
		padding: 8px 10px;
		align-self: stretch;
	}
	.k-judul {
		font-size: 10.5px;
		color: #4b5563;
		line-height: 1.3;
	}
	.k-nilai {
		font-size: 20px;
		font-weight: 700;
		margin-top: 2px;
	}
	.k-ubah {
		font-size: 10px;
		color: #4b5563;
	}
	.blok h2,
	.lampiran h3 {
		font-size: 12.5px;
		font-weight: 600;
		margin-bottom: 4px;
	}
	.blok :global(svg) {
		max-width: 100%;
		height: auto;
	}
	.tbl {
		width: 100%;
		border-collapse: collapse;
	}
	.tbl th,
	.tbl td {
		padding: 4px 8px;
		border-bottom: 1px solid #d1d5db;
		text-align: right;
		font-variant-numeric: tabular-nums;
	}
	.tbl thead th {
		background: #f3f4f6;
		border-top: 1px solid #6b7280;
		border-bottom: 1px solid #6b7280;
		font-weight: 600;
		vertical-align: bottom;
	}
	.tbl .kiri {
		text-align: left;
		font-weight: 500;
	}
	.tbl tr.total th,
	.tbl tr.total td {
		font-weight: 700;
		border-top: 1px solid #6b7280;
		border-bottom: 1px solid #6b7280;
	}
	.kaki {
		border-top: 1px solid #9ca3af;
		padding-top: 8px;
		margin-top: 8px;
		color: #374151;
		line-height: 1.5;
	}
	.lampiran {
		break-before: page;
		padding-top: 24px;
	}
	.lampiran-judul {
		font-size: 18px;
		font-weight: 700;
		margin-bottom: 10px;
	}
	.ms {
		width: 100%;
		border-collapse: collapse;
		margin-bottom: 14px;
		line-height: 1.45;
	}
	.ms th,
	.ms td {
		text-align: left;
		vertical-align: top;
		padding: 5px 8px;
		border-bottom: 1px solid #d1d5db;
	}
	.ms th {
		width: 24%;
		font-weight: 600;
	}
	@page {
		size: A4;
		margin: 14mm 12mm;
	}
	@media print {
		:global(aside) {
			display: none !important;
		}
		:global(.h-screen) {
			display: block !important;
			height: auto !important;
			overflow: visible !important;
		}
		:global(main) {
			overflow: visible !important;
		}
		.layar {
			background: #fff;
			padding: 0;
		}
		.alat {
			display: none;
		}
		.kertas {
			box-shadow: none;
			width: auto;
			padding: 0;
		}
	}
</style>
