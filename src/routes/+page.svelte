<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Beranda: dasbor widget pilihan operator (docs/spec/dasbor-dan-publikasi.md). -->
<script lang="ts">
	import { onMount } from 'svelte';
	import {
		api,
		type DataBeranda,
		type DataWidget,
		type Indicator,
		type Widget,
		type WidgetInput
	} from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import KartuWidget from '#lib/dasbor/KartuWidget.svelte';
	import DialogWidget from '#lib/dasbor/DialogWidget.svelte';
	import DialogEkspor from '#lib/dasbor/DialogEkspor.svelte';
	import { judulWidget } from '#lib/format-dasbor';

	let data = $state<DataBeranda | null>(null);
	let periode = $state<string | null>(null);
	let memuat = $state(true);
	let galat = $state('');
	let pesan = $state('');
	let atur = $state(false);
	let menghitung = $state(false);

	let indikator = $state<Indicator[]>([]);
	let kelompok = $state<Record<number, string>>({});
	let dlgWidget = $state(false);
	let widgetUbah = $state<Widget | null>(null);
	let dlgEkspor = $state(false);
	let dlgHapus = $state(false);
	let hapusTarget = $state<DataWidget | null>(null);
	let seret = $state<number | null>(null);

	const KOLOM: Record<string, string> = {
		kecil: 'col-span-4 md:col-span-2 xl:col-span-1',
		sedang: 'col-span-4 xl:col-span-2',
		lebar: 'col-span-4'
	};

	async function muat(p: string | null = periode) {
		memuat = true;
		galat = '';
		try {
			data = await api.beranda.data(p);
			periode = data.period;
		} catch (e) {
			galat = String(e);
		} finally {
			memuat = false;
		}
	}

	async function muatIndikator() {
		const [inds, ds] = await Promise.all([api.indicator.daftar(), api.dataset.daftar()]);
		const varDs: Record<number, string> = {};
		for (const d of ds) for (const v of await api.variable.daftar(d.id)) varDs[v.id] = d.name;
		indikator = inds;
		kelompok = Object.fromEntries(
			inds.map((i) => [i.id, varDs[i.variables[0]?.variable_id ?? -1] ?? 'Lainnya'])
		);
	}

	onMount(async () => {
		await muat(null);
		muatIndikator().catch((e) => console.error('Gagal memuat daftar indikator:', e));
	});

	const perluHitung = $derived(data?.widgets.some((w) => w.belum_dihitung || w.usang) ?? false);
	const adaPublikasi = $derived(data?.widgets.some((w) => w.boleh_publikasi) ?? false);
	const kesiapan = $derived.by(() => {
		const k = data?.kesiapan ?? [];
		const ada = k.filter((d) => d.status !== null);
		return {
			total: k.length,
			ada: ada.length,
			siap: ada.filter((d) => ['disetujui', 'diserahkan', 'diterima'].includes(d.status ?? ''))
				.length
		};
	});

	async function hitungSemua() {
		menghitung = true;
		pesan = '';
		try {
			const n = await api.indicator.hitungSemua();
			pesan = `${n} hasil indikator dihitung.`;
			await muat();
		} catch (e) {
			galat = String(e);
		} finally {
			menghitung = false;
		}
	}

	async function simpanWidget(input: WidgetInput) {
		if (widgetUbah) await api.beranda.ubah(widgetUbah.id, input);
		else await api.beranda.tambah(input);
		await muat();
	}

	async function urutkan(ids: number[]) {
		await api.beranda.urutkan(ids);
		await muat();
	}

	function geser(id: number, arah: -1 | 1) {
		if (!data) return;
		const ids = data.widgets.map((w) => w.widget.id);
		const i = ids.indexOf(id);
		const j = i + arah;
		if (i < 0 || j < 0 || j >= ids.length) return;
		[ids[i], ids[j]] = [ids[j]!, ids[i]!];
		urutkan(ids);
	}

	function lepas(target: number) {
		if (!data || seret === null || seret === target) return;
		const ids = data.widgets.map((w) => w.widget.id).filter((x) => x !== seret);
		ids.splice(ids.indexOf(target), 0, seret);
		seret = null;
		urutkan(ids);
	}
</script>

<div class="p-6 max-w-[1280px] flex flex-col gap-5">
	<div class="flex flex-wrap items-end justify-between gap-4">
		<div>
			<h1 class="text-xl font-semibold">Beranda</h1>
			<p class="text-sm mt-1" style="color:var(--muted)">
				Ringkasan indikator DPMD{data?.kabupaten ? ` Kabupaten ${data.kabupaten}` : ''}. Angka
				dihitung otomatis setiap impor selesai.
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-2">
			{#if data && data.periode.length > 0}
				<div
					role="group"
					aria-label="Pilih tahun"
					class="flex border rounded-md overflow-hidden"
					style="border-color:var(--border)"
				>
					{#each data.periode as p (p)}
						<button
							type="button"
							aria-pressed={p === periode}
							onclick={() => muat(p)}
							class="px-3 py-1.5 text-sm font-medium {p === periode
								? 'bg-blue-600 text-white'
								: 'bg-white text-gray-700 hover:bg-gray-50'}"
						>
							{p}
						</button>
					{/each}
				</div>
			{/if}
			{#if perluHitung}
				<Button onclick={hitungSemua} disabled={menghitung}
					>{menghitung ? 'Menghitung…' : 'Hitung semua indikator'}</Button
				>
			{/if}
			<Button aria-pressed={atur} onclick={() => (atur = !atur)}
				>{atur ? 'Selesai mengatur' : 'Atur tata letak'}</Button
			>
			<Button
				onclick={() => {
					widgetUbah = null;
					dlgWidget = true;
				}}>+ Tambah widget</Button
			>
			<Button
				varian="utama"
				disabled={!adaPublikasi}
				title={adaPublikasi ? '' : 'Belum ada data berstatus Disetujui untuk tahun ini'}
				onclick={() => (dlgEkspor = true)}
			>
				Ekspor untuk website
			</Button>
		</div>
	</div>

	{#if pesan}<p class="text-sm" style="color:var(--success)" role="status">{pesan}</p>{/if}
	{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}

	{#if memuat && !data}
		<p class="text-sm" style="color:var(--muted)">Memuat…</p>
	{:else if data}
		<section
			aria-label="Kesiapan data"
			class="rounded-lg border bg-white p-4 flex flex-wrap gap-6 items-center"
			style="border-color:var(--border)"
		>
			<div class="flex-1 min-w-[260px]">
				<div class="font-medium text-sm">Kesiapan data tahun {data.period ?? '—'}</div>
				<div class="text-sm" style="color:var(--muted)">
					{kesiapan.ada} dari {kesiapan.total} dataset sudah punya data tahun ini; {kesiapan.siap} sudah
					disetujui Walidata Pendukung atau lebih.
				</div>
				<div class="h-2 rounded bg-gray-200 mt-2 overflow-hidden flex" aria-hidden="true">
					<div
						class="h-full bg-green-700"
						style="width:{kesiapan.total ? (kesiapan.siap / kesiapan.total) * 100 : 0}%"
					></div>
					<div
						class="h-full bg-gray-400"
						style="width:{kesiapan.total
							? ((kesiapan.ada - kesiapan.siap) / kesiapan.total) * 100
							: 0}%"
					></div>
				</div>
			</div>
			<ul class="flex flex-wrap gap-2 text-sm">
				{#each data.kesiapan as d (d.dataset_id)}
					<li class="flex items-center gap-1.5">
						<a href="/katalog/{d.dataset_id}" class="hover:underline">{d.name}</a>
						<StatusBadge status={d.status} />
					</li>
				{/each}
			</ul>
		</section>

		{#if data.widgets.length === 0}
			<div
				class="rounded-lg border-2 border-dashed p-8 text-center text-sm"
				style="border-color:var(--border);color:var(--muted)"
			>
				Belum ada widget. Tekan “+ Tambah widget” untuk memilih indikator yang ditampilkan.
			</div>
		{:else}
			<div class="grid grid-cols-4 gap-4" aria-busy={memuat}>
				{#each data.widgets as w (w.widget.id)}
					<div
						class="{KOLOM[w.widget.size]} {atur ? 'cursor-grab' : ''} {seret === w.widget.id
							? 'opacity-50'
							: ''}"
						draggable={atur}
						role={atur ? 'listitem' : undefined}
						ondragstart={() => (seret = w.widget.id)}
						ondragend={() => (seret = null)}
						ondragover={(e) => {
							if (atur) e.preventDefault();
						}}
						ondrop={(e) => {
							e.preventDefault();
							lepas(w.widget.id);
						}}
					>
						<KartuWidget
							{w}
							period={data.period}
							{atur}
							onnaik={() => geser(w.widget.id, -1)}
							onturun={() => geser(w.widget.id, 1)}
							onubah={() => {
								widgetUbah = w.widget;
								dlgWidget = true;
							}}
							onhapus={() => {
								hapusTarget = w;
								dlgHapus = true;
							}}
						/>
					</div>
				{/each}
			</div>
			{#if atur}
				<p class="text-xs" style="color:var(--muted)">
					Geser widget untuk memindah, atau pakai tombol panah. Urutan tersimpan otomatis.
				</p>
			{/if}
		{/if}

		<DialogEkspor bind:terbuka={dlgEkspor} {data} />
	{/if}
</div>

<DialogWidget
	bind:terbuka={dlgWidget}
	{indikator}
	{kelompok}
	awal={widgetUbah}
	onsimpan={simpanWidget}
/>
<ConfirmDialog
	bind:terbuka={dlgHapus}
	judul="Hapus widget?"
	pesan={hapusTarget
		? `Widget “${judulWidget(hapusTarget, data?.period ?? null)}” dihapus dari Beranda. Data dan indikatornya tidak terhapus.`
		: ''}
	labelKonfirmasi="Hapus"
	bahaya
	onkonfirmasi={async () => {
		if (hapusTarget) await api.beranda.hapus(hapusTarget.widget.id);
		hapusTarget = null;
		await muat();
	}}
/>
