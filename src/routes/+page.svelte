<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Beranda: dasbor widget pilihan operator (docs/spec/dasbor-dan-publikasi.md). -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import {
		api,
		type DataBeranda,
		type DataWidget,
		type Indicator,
		type SyaratPeriode,
		type Widget,
		type WidgetInput
	} from '#lib/api';
	import ImporIsian from '#lib/ImporIsian.svelte';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import KartuWidget from '#lib/dasbor/KartuWidget.svelte';
	import DialogWidget from '#lib/dasbor/DialogWidget.svelte';
	import DialogEkspor from '#lib/dasbor/DialogEkspor.svelte';
	import LangkahAwal from '#lib/dasbor/LangkahAwal.svelte';
	import PerluDikerjakan from '#lib/dasbor/PerluDikerjakan.svelte';
	import { judulWidget, widgetDataset, widgetStandar } from '#lib/format-dasbor';
	import { formatWaktu } from '#lib/format';

	let data = $state<DataBeranda | null>(null);
	let periode = $state<string | null>(null);
	let memuat = $state(true);
	let galat = $state('');
	let pesan = $state('');
	let atur = $state(false);
	let menghitung = $state(false);

	/** Syarat langkah berikutnya semua dataset; `null` selama belum dimuat. */
	let syarat = $state<SyaratPeriode[] | null>(null);

	let indikator = $state<Indicator[]>([]);
	let acuan = $state<Record<number, string>>({});
	let kelompok = $state<Record<number, string>>({});
	/** Dataset yang sedang dibuka; disimpan di perangkat agar dibuka lagi berikutnya. */
	let dsAktif = $state<number | null>(null);
	let dlgStandar = $state(false);
	let membuat = $state(false);
	const KUNCI_DS = 'tabularium.beranda.dataset';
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

	/** Tahun yang sedang dipilih, atau tahun terbaru dataset itu bila datanya tidak ada di tahun itu. */
	function periodeCocok(d: DataBeranda, id: number | null): string | null {
		const milik = d.kesiapan.find((k) => k.dataset_id === id)?.periode ?? [];
		return milik.length === 0 || (d.period && milik.includes(d.period))
			? d.period
			: milik[milik.length - 1];
	}

	async function muat(p: string | null = periode) {
		memuat = true;
		galat = '';
		try {
			data = await api.beranda.data(p);
			periode = data.period;
			if (dsAktif === null || !data.kesiapan.some((d) => d.dataset_id === dsAktif)) {
				const simpan =
					Number(page.url.searchParams.get('dataset')) || Number(localStorage.getItem(KUNCI_DS));
				const punyaWidget = data.kesiapan.find((d) =>
					data!.widgets.some((w) => w.dataset_ids.includes(d.dataset_id))
				);
				dsAktif =
					data.kesiapan.find((d) => d.dataset_id === simpan)?.dataset_id ??
					punyaWidget?.dataset_id ??
					data.kesiapan[0]?.dataset_id ??
					null;
			}
			const cocok = periodeCocok(data, dsAktif);
			if (cocok !== periode) {
				data = await api.beranda.data(cocok);
				periode = data.period;
			}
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
		acuan = Object.fromEntries(ds.map((d) => [d.id, d.list_kind]));
		kelompok = Object.fromEntries(
			inds.map((i) => [i.id, varDs[i.variables[0]?.variable_id ?? -1] ?? 'Lainnya'])
		);
	}

	async function muatSyarat() {
		try {
			syarat = await api.periode.syarat();
		} catch (e) {
			syarat = null;
			galat = String(e);
		}
	}

	async function muatAwal() {
		await muat(null);
		await muatSyarat();
	}

	onMount(async () => {
		await muatAwal();
		muatIndikator().catch((e) => console.error('Gagal memuat daftar indikator:', e));
	});

	const perluHitung = $derived(data?.widgets.some((w) => w.usang) ?? false);
	const ds = $derived(data?.kesiapan.find((d) => d.dataset_id === dsAktif) ?? null);
	const tampil = $derived(data ? widgetDataset(data.widgets, dsAktif) : []);
	const dataTampil = $derived(data ? { ...data, widgets: tampil } : null);
	const indikatorDs = $derived(indikator.filter((i) => ds && kelompok[i.id] === ds.name));

	const adaRincian = $derived(dsAktif === null || acuan[dsAktif] !== 'tunggal');

	function pilihDataset(id: number) {
		dsAktif = id;
		localStorage.setItem(KUNCI_DS, String(id));
		atur = false;
		if (data && periodeCocok(data, id) !== periode) muat();
	}

	/** Dari daftar "Perlu dikerjakan": buka dataset pada periode yang dimaksud. */
	function bukaDataset(id: number, p: string | null) {
		pilihDataset(id);
		if (p && p !== periode) muat(p);
	}

	async function buatStandar(ganti: boolean) {
		membuat = true;
		galat = '';
		try {
			if (ganti)
				for (const w of tampil.filter((w) => w.dataset_ids.length === 1))
					await api.beranda.hapus(w.widget.id);
			for (const w of widgetStandar(indikatorDs, adaRincian)) await api.beranda.tambah(w);
			await muat();
		} catch (e) {
			galat = String(e);
		} finally {
			membuat = false;
		}
	}

	async function hitungSemua() {
		menghitung = true;
		pesan = '';
		try {
			const n = await api.indicator.hitungSemua();
			pesan = `${n} angka indikator diperbarui.`;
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
		const lihat = tampil.map((w) => w.widget.id);
		const k = lihat.indexOf(id);
		const lain = lihat[k + arah];
		if (k < 0 || lain === undefined) return;
		const i = ids.indexOf(id);
		const j = ids.indexOf(lain);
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

<div class="dasbor p-6 w-full flex flex-col gap-5">
	{#if data && data.kesiapan.length === 0}
		{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
		<LangkahAwal
			onselesai={async () => {
				await muatAwal();
				await muatIndikator();
			}}
		/>
	{:else}
		<div class="flex flex-wrap items-center justify-between gap-4">
			<div class="flex items-center gap-3 min-w-0">
				<label for="pilih-dataset" class="sr-only">Dataset</label>
				<select
					id="pilih-dataset"
					class="text-xl font-semibold bg-transparent pr-2 py-1 rounded hover:bg-gray-100 cursor-pointer max-w-[520px]"
					value={dsAktif ?? ''}
					onchange={(e) => pilihDataset(Number((e.currentTarget as HTMLSelectElement).value))}
					disabled={!data || data.kesiapan.length === 0}
				>
					{#each data?.kesiapan ?? [] as d (d.dataset_id)}
						<option value={d.dataset_id}>{d.name}</option>
					{/each}
				</select>
				{#if ds}<StatusBadge status={ds.status} />{/if}
			</div>
			<div class="flex flex-wrap items-center gap-2">
				{#if ds && ds.periode.length > 0}
					<div
						role="group"
						aria-label="Pilih tahun"
						class="flex border rounded-md overflow-hidden"
						style="border-color:var(--border)"
					>
						{#each ds.periode as p (p)}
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
				<Button aria-pressed={atur} onclick={() => (atur = !atur)} disabled={!ds}
					>{atur ? 'Selesai' : 'Ubah dasbor'}</Button
				>
				<Button
					varian="utama"
					disabled={!tampil.some((w) => w.boleh_publikasi)}
					title={tampil.some((w) => w.boleh_publikasi)
						? ''
						: 'Data dataset ini belum berstatus Disetujui untuk tahun ini'}
					onclick={() => (dlgEkspor = true)}
				>
					Ekspor
				</Button>
			</div>
		</div>

		{#if ds && (ds.sumber || ds.diimpor_pada || ds.temuan.length)}
			<p class="text-xs -mt-3 flex flex-wrap gap-x-3" style="color:var(--muted)">
				{#if ds.sumber}<span class="line-clamp-1 max-w-[720px]" title={ds.sumber}
						>Sumber: {ds.sumber}</span
					>{/if}
				{#if ds.diimpor_pada}<span>Diimpor {formatWaktu(ds.diimpor_pada)}</span>{/if}
				{#each ds.temuan as t (t)}<span style="color:#92400e">⚠ {t}</span>{/each}
			</p>
		{/if}

		{#if perluHitung}
			<div
				class="rounded-md px-4 py-2 text-sm flex items-center justify-between gap-3"
				style="background:#eff6ff;color:#1e3a8a"
				role="status"
			>
				<span>Ada data yang berubah. Angka di bawah belum diperbarui.</span>
				<Button onclick={hitungSemua} disabled={menghitung}
					>{menghitung ? 'Menghitung…' : 'Hitung ulang'}</Button
				>
			</div>
		{/if}
		{#if pesan}<p class="text-sm" style="color:var(--success)" role="status">{pesan}</p>{/if}
		{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}

		{#if ds && syarat}
			<PerluDikerjakan
				{ds}
				{periode}
				datasets={data?.kesiapan ?? []}
				{syarat}
				onbuka={bukaDataset}
				onberubah={async () => {
					await muat();
					await muatSyarat();
				}}
			/>
		{/if}

		{#if memuat && !data}
			<p class="text-sm" style="color:var(--muted)">Memuat…</p>
		{:else if data && ds}
			{#if tampil.length === 0}
				<div
					class="rounded-lg border-2 border-dashed p-10 flex flex-col items-center gap-3 text-center text-sm"
					style="border-color:var(--border);color:var(--muted)"
				>
					<p>Belum ada widget untuk {ds.name}.</p>
					{#if indikatorDs.length > 0}
						<Button varian="utama" onclick={() => buatStandar(false)} disabled={membuat}
							>{membuat ? 'Membuat…' : 'Buat widget standar'}</Button
						>
						<p class="text-xs max-w-[460px]">
							Susunan yang sama untuk setiap dataset: kartu angka, grafik rincian, tren, dan tabel
							ringkasan. Bisa diubah sesudahnya.
						</p>
					{:else}
						<p class="text-xs">
							Dataset ini belum punya indikator. Buat dulu di menu <a
								href="/intelijen"
								class="underline">Indikator</a
							>.
						</p>
					{/if}
				</div>
			{:else}
				<div class="grid grid-cols-4 gap-4" aria-busy={memuat}>
					{#each tampil as w (w.widget.id)}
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
			{/if}

			{#if atur}
				<div class="flex flex-wrap items-center gap-3">
					<Button
						onclick={() => {
							widgetUbah = null;
							dlgWidget = true;
						}}>+ Tambah widget</Button
					>
					<ImporIsian
						label="Impor widget"
						lembar={['Widget']}
						onselesai={async () => {
							await muatIndikator();
							await muat();
						}}
					/>
					{#if tampil.length > 0 && indikatorDs.length > 0}
						<Button onclick={() => (dlgStandar = true)} disabled={membuat}
							>Kembalikan ke widget standar</Button
						>
					{/if}
					<span class="text-xs" style="color:var(--muted)"
						>Geser widget atau pakai tombol panah untuk mengatur urutan.</span
					>
				</div>
			{/if}

			{#if dataTampil}<DialogEkspor
					bind:terbuka={dlgEkspor}
					data={dataTampil}
					namaDataset={ds.name}
				/>{/if}
		{/if}
	{/if}
</div>

<DialogWidget
	bind:terbuka={dlgWidget}
	{indikator}
	{kelompok}
	awal={widgetUbah}
	utama={ds?.name ?? null}
	onsimpan={simpanWidget}
/>
<ConfirmDialog
	bind:terbuka={dlgStandar}
	judul="Kembalikan ke widget standar?"
	pesan={`Widget ${ds?.name ?? ''} yang ada sekarang diganti dengan susunan standar. Widget lintas dataset tidak disentuh. Data dan indikator tidak terhapus.`}
	labelKonfirmasi="Ganti"
	onkonfirmasi={() => buatStandar(true)}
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

<style>
	/* Dasbor memenuhi jendela; grafik tetap ukuran aslinya (teks tidak membesar), di tengah sel. */
	.dasbor :global(article svg) {
		display: block;
		max-width: 100%;
		height: auto;
		margin: 0 auto;
	}
</style>
