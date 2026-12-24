<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Isi dataset baris bebas: cari, tambah, ubah, hapus, dan ekspor per periode. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { save } from '@tauri-apps/plugin-dialog';
	import {
		api,
		type BarisData,
		type Dataset,
		type DatasetPeriod,
		type HalamanBaris
	} from '#lib/api';
	import { numerik, tampilSel } from '#lib/format-baris';
	import { namaBerkas } from '#lib/format-dasbor';
	import { akibatPerbaikan } from '#lib/format-kualitas';
	import { contohPeriode, periksaPeriode } from '#lib/periode';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import DialogBaris from './DialogBaris.svelte';

	let {
		dataset,
		periodeAwal,
		onberubah
	}: { dataset: Dataset; periodeAwal: string | null; onberubah: () => void | Promise<void> } =
		$props();

	const UKURAN = 50;

	let daftarPeriode = $state<DatasetPeriod[]>([]);
	let periode = $state('');
	let hal = $state<HalamanBaris | null>(null);
	let cari = $state('');
	let mulai = $state(0);
	let galat = $state('');
	let pesan = $state('');
	let form = $state<{ baris: BarisData | null; periode: string } | null>(null);
	let hapus = $state<BarisData | null>(null);
	let dlgHapus = $state(false);
	let periodeBaru = $state<string | null>(null);

	let orang = $state<BarisData | null>(null);
	let dlgOrang = $state(false);

	const pribadi = $derived(hal?.kolom.some((k) => k.is_personal) ?? false);
	const tanpaPeriode = $derived(dataset.period_type === 'tanpa_periode');
	const status = (p: string) => daftarPeriode.find((x) => x.period_value === p)?.status ?? 'draf';

	async function muat() {
		try {
			hal = await api.baris.halaman(dataset.id, periode, cari, mulai, UKURAN);
		} catch (e) {
			galat = String(e);
		}
	}

	async function muatPeriode(pilih: string | null) {
		daftarPeriode = await api.periode.daftar(dataset.id);
		const p = daftarPeriode.find((x) => x.period_value === pilih) ?? daftarPeriode.at(0);
		periode = p?.period_value ?? '';
		mulai = 0;
		await muat();
	}
	onMount(() => muatPeriode(periodeAwal).catch((e) => (galat = String(e))));

	let tunda: ReturnType<typeof setTimeout> | undefined;
	function ketikCari(t: string) {
		cari = t;
		clearTimeout(tunda);
		tunda = setTimeout(() => {
			mulai = 0;
			muat();
		}, 250);
	}

	function tambah() {
		galat = pesan = '';
		if (tanpaPeriode || daftarPeriode.length) form = { baris: null, periode };
		else periodeBaru = '';
	}

	function bukaPeriodeBaru(e: SubmitEvent) {
		e.preventDefault();
		const p = (periodeBaru ?? '').trim();
		galat = periksaPeriode(dataset.period_type, p) ?? '';
		if (galat) return;
		periodeBaru = null;
		form = { baris: null, periode: p };
	}

	async function selesai(p: string) {
		pesan = 'Tersimpan. Rekapnya sudah dihitung ulang.';
		const posisi = p === periode ? mulai : 0;
		await muatPeriode(p);
		if (posisi) {
			mulai = posisi;
			await muat();
		}
		await onberubah();
	}

	async function ekspor() {
		galat = pesan = '';
		try {
			const path = await save({
				defaultPath: `${namaBerkas(`${dataset.name} ${periode}`)}.xlsx`,
				filters: [{ name: 'Excel', extensions: ['xlsx'] }]
			});
			if (!path) return;
			const n = await api.baris.ekspor(dataset.id, periode, path);
			pesan = pribadi
				? `${n} baris disimpan ke Excel tanpa kolom data pribadi.`
				: `${n} baris disimpan ke Excel. Setelah disunting, berkasnya bisa diimpor lagi.`;
		} catch (e) {
			galat = String(e);
		}
	}
</script>

{#if galat}<p class="text-sm text-red-700 mb-3" role="alert">{galat}</p>{/if}
{#if pesan}<p class="text-sm text-green-700 mb-3" role="status">{pesan}</p>{/if}

{#if hal}
	<div class="flex flex-wrap items-center gap-2 mb-3 text-sm">
		{#if !tanpaPeriode && daftarPeriode.length}
			<select
				aria-label="Periode"
				value={periode}
				onchange={(e) => {
					periode = e.currentTarget.value;
					mulai = 0;
					muat();
				}}
				class="kotak"
			>
				{#each daftarPeriode as p (p.id)}<option value={p.period_value}>{p.period_value}</option
					>{/each}
			</select>
		{/if}
		{#if daftarPeriode.length}<StatusBadge status={status(periode)} />{/if}
		<input
			type="search"
			aria-label="Cari baris"
			placeholder="Cari di semua kolom"
			value={cari}
			oninput={(e) => ketikCari(e.currentTarget.value)}
			class="kotak grow max-w-72"
		/>
		<span class="grow" style="color:var(--muted)">
			{cari.trim()
				? `${tampilSel({ data_type: 'integer', name: '' }, hal.cocok)} dari `
				: ''}{tampilSel({ data_type: 'integer', name: '' }, hal.total)} baris
		</span>
		<Button onclick={ekspor} disabled={hal.total === 0}>Ekspor Excel</Button>
		<a
			href="/pengumpulan?dataset={dataset.id}"
			class="px-3 py-1.5 rounded border bg-white"
			style="border-color:var(--border)">Impor</a
		>
		{#if !tanpaPeriode && daftarPeriode.length}
			<Button onclick={() => (periodeBaru = '')}>Periode baru</Button>
		{/if}
		<Button varian="utama" onclick={tambah}>Tambah baris</Button>
	</div>

	{#if periodeBaru !== null}
		<form onsubmit={bukaPeriodeBaru} class="flex items-end gap-2 mb-3 text-sm">
			<label
				>Periode baris yang ditambahkan
				<input
					bind:value={periodeBaru}
					placeholder={contohPeriode(dataset.period_type)}
					class="kotak block mt-1 w-40"
				/>
			</label>
			<Button type="submit" varian="utama">Lanjut</Button>
			<Button onclick={() => (periodeBaru = null)}>Batal</Button>
		</form>
	{/if}

	{#if hal.total === 0}
		<EmptyState judul="Belum ada baris">
			<a class="underline" href="/pengumpulan?dataset={dataset.id}">Impor berkas Excel atau CSV</a>.
			Kolomnya bisa dibuat dari judul di berkas.
		</EmptyState>
	{:else if hal.baris.length === 0}
		<EmptyState judul="Tidak ada baris yang cocok" />
	{:else}
		<div
			class="border rounded-lg overflow-auto bg-white max-h-[65vh]"
			style="border-color:var(--border)"
		>
			<table class="w-full text-sm">
				<thead class="sticky top-0" style="background:var(--bg)">
					<tr>
						{#if pribadi}
							<th scope="col" class="px-3 py-2 font-medium text-left">Baris</th>
						{/if}
						{#each hal.kolom as k (k.id)}
							<th
								scope="col"
								class="px-3 py-2 font-medium whitespace-nowrap {numerik(k)
									? 'text-right'
									: 'text-left'}">{k.name}</th
							>
						{/each}
						<th scope="col" class="px-3 py-2"><span class="sr-only">Tindakan</span></th>
					</tr>
				</thead>
				<tbody>
					{#each hal.baris as b (b.id)}
						<tr class="border-t" style="border-color:var(--border)">
							{#if pribadi}
								<td class="px-3 py-1.5" style="color:var(--muted)">#{b.id}</td>
							{/if}
							{#each hal.kolom as k, i (k.id)}
								<td class="px-3 py-1.5 {numerik(k) ? 'text-right tabular-nums' : ''}">
									{#if b.terhapus && k.is_personal}<span style="color:var(--muted)">Dihapus</span
										>{:else if b.sel[i] === null}<span
											style="color:var(--muted)"
											title="Belum diisi">—</span
										>{:else}{tampilSel(k, b.sel[i])}{/if}
								</td>
							{/each}
							<td class="px-3 py-1.5 whitespace-nowrap text-right">
								{#if !b.terhapus}
									<Button varian="teks" onclick={() => (form = { baris: b, periode })}>Ubah</Button>
								{/if}
								<Button
									varian="teks"
									onclick={() => {
										hapus = b;
										dlgHapus = true;
									}}>Hapus</Button
								>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
		{#if hal.cocok > UKURAN}
			<div class="flex items-center justify-end gap-2 mt-3 text-sm">
				<span style="color:var(--muted)"
					>Baris {mulai + 1} sampai {Math.min(mulai + UKURAN, hal.cocok)}</span
				>
				<Button
					disabled={mulai === 0}
					onclick={() => {
						mulai -= UKURAN;
						muat();
					}}>Sebelumnya</Button
				>
				<Button
					disabled={mulai + UKURAN >= hal.cocok}
					onclick={() => {
						mulai += UKURAN;
						muat();
					}}>Berikutnya</Button
				>
			</div>
		{/if}
	{/if}
{/if}

{#if form && hal}
	{@const p = form.periode}
	<DialogBaris
		datasetId={dataset.id}
		periode={p}
		status={status(p)}
		kolom={hal.kolom}
		baris={form.baris}
		ontutup={() => (form = null)}
		onsimpan={() => selesai(p)}
		onhapusorang={() => {
			orang = form?.baris ?? null;
			form = null;
			dlgOrang = true;
		}}
	/>
{/if}
<ConfirmDialog
	bind:terbuka={dlgHapus}
	judul="Hapus baris?"
	pesan={[
		pribadi
			? 'Orang ini tidak lagi dihitung di rekap periode ini. Untuk menghapus identitasnya saja tanpa mengubah rekap, buka Ubah lalu pilih Hapus data orang ini.'
			: '',
		(hapus?.sel ?? [])
			.filter((v) => v !== null)
			.slice(0, 4)
			.join(', '),
		akibatPerbaikan(status(periode)) ?? ''
	]
		.filter(Boolean)
		.join('\n\n')}
	labelKonfirmasi="Hapus"
	bahaya
	mintaAlasan
	onkonfirmasi={async (alasan) => {
		if (!hapus) return;
		await api.baris.hapus(
			dataset.id,
			periode,
			hapus.id,
			alasan,
			akibatPerbaikan(status(periode)) !== null
		);
		await selesai(periode);
	}}
/>
<ConfirmDialog
	bind:terbuka={dlgOrang}
	judul="Hapus data orang ini?"
	pesan={`${(orang?.sel ?? []).filter((v, i) => v !== null && hal?.kolom[i]?.is_personal).join(', ')}\n\n${
		hal?.kolom.some((k) => k.role === 'key')
			? 'Kolom pribadi dan pengenalnya dihapus dari semua periode'
			: 'Kolom pribadinya dihapus dari baris ini saja, karena dataset ini tidak punya pengenal'
	}, dan tidak bisa dikembalikan. Rekapnya tidak berubah.\n\nCadangan lama dan berkas Excel aslinya masih memuat data ini. Jangan menulis nama di alasan, karena alasan tersimpan di riwayat.`}
	labelKonfirmasi="Hapus data"
	bahaya
	mintaAlasan
	onkonfirmasi={async (alasan) => {
		if (!orang) return;
		const h = await api.baris.hapusOrang(dataset.id, orang.id, alasan);
		await muat();
		await onberubah();
		pesan = `Data pribadinya dihapus dari ${h.baris} baris${tanpaPeriode ? '' : `, periode ${h.periode.join(', ')}`}. Rekapnya tidak berubah.`;
	}}
/>

<style>
	.kotak {
		border: 1px solid var(--border);
		border-radius: 0.25rem;
		padding: 0.375rem 0.5rem;
		background: #fff;
	}
</style>
