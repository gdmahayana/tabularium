<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Rekap baris bebas. Setiap rekap menjadi variabel dan indikator, sehingga tampil di dasbor. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { api, type Kolom, type Rekap } from '#lib/api';
	import { namaRekap, numerik } from '#lib/format-baris';
	import ImporIsian from '#lib/ImporIsian.svelte';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';

	let {
		datasetId,
		rincian,
		onberubah
	}: {
		datasetId: number;
		/** Sebutan rincian rekap ("OPD"), atau null bila tidak dirinci. */
		rincian: string | null;
		onberubah: () => void | Promise<void>;
	} = $props();

	/** Satu rekap per isi kolom, dibatasi supaya kolom seperti nama barang tidak menjadi ratusan. */
	const MAKS_SEKALIGUS = 20;

	let rekap = $state<Rekap[]>([]);
	let kolom = $state<Kolom[]>([]);
	let isi = $state<[string, number][]>([]);
	let tampil = $state(false);
	let f = $state({ jumlahkan: '', saring: '', nilai: '', nama: '' });
	let namaDiubah = $state(false);
	let galat = $state('');
	let pesan = $state('');
	let proses = $state(false);
	let arsip = $state<Rekap | null>(null);
	let dlgArsip = $state(false);

	const angka = $derived(kolom.filter(numerik));
	const penyaring = $derived(kolom.filter((k) => !numerik(k) && k.role === null));
	const dijumlah = $derived(angka.find((k) => String(k.id) === f.jumlahkan));
	const disaring = $derived(penyaring.find((k) => String(k.id) === f.saring));
	const hitungan = $derived(rekap.find((r) => r.measure === 'count' && !r.filter_column_id));
	const dasar = $derived(dijumlah ? `Total ${dijumlah.name}` : (hitungan?.name ?? 'Jumlah baris'));
	const semua = $derived(f.nilai === '*');
	const usulan = $derived(
		namaRekap(
			dasar,
			disaring && f.nilai && !semua ? { kolom: disaring.name, isi: f.nilai } : undefined
		)
	);
	const satuan = $derived(dijumlah ? (dijumlah.unit ?? '') : (hitungan?.unit ?? 'baris'));

	async function muat() {
		try {
			[rekap, kolom] = await Promise.all([api.baris.rekap(datasetId), api.baris.kolom(datasetId)]);
		} catch (e) {
			galat = String(e);
		}
	}
	onMount(muat);

	async function segarkan() {
		await muat();
		await onberubah();
	}

	async function gantiSaring() {
		f.nilai = '';
		isi = [];
		if (!f.saring) return;
		try {
			isi = await api.baris.isiKolom(datasetId, Number(f.saring));
		} catch (e) {
			galat = String(e);
		}
	}

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		proses = true;
		galat = pesan = '';
		const nilai = semua ? isi.map(([t]) => t) : [f.nilai || null];
		const terkunci = new Set<string>();
		let dibuat = 0;
		try {
			for (const n of nilai) {
				const nama =
					semua && n && disaring ? namaRekap(dasar, { kolom: disaring.name, isi: n }) : usulan;
				// Rekap yang sudah ada tidak dibuat dua kali.
				if (semua && rekap.some((r) => r.name.toLowerCase() === nama.toLowerCase())) continue;
				const lewat = await api.baris.buatRekap({
					dataset_id: datasetId,
					name: !semua && namaDiubah ? f.nama : nama,
					unit: satuan || null,
					measure: dijumlah ? 'sum' : 'count',
					column_id: dijumlah?.id ?? null,
					filter_column_id: disaring?.id ?? null,
					filter_value: n
				});
				lewat.forEach((p) => terkunci.add(p));
				dibuat++;
			}
			pesan = `${dibuat} rekap dibuat dan sudah menjadi indikator.${
				terkunci.size
					? ` Periode ${[...terkunci].sort().join(', ')} tidak dihitung karena datanya sudah melewati Draf.`
					: ''
			}`;
			tampil = false;
			f = { jumlahkan: '', saring: '', nilai: '', nama: '' };
			namaDiubah = false;
		} catch (err) {
			galat = String(err);
		} finally {
			proses = false;
			await muat();
			await onberubah();
		}
	}
</script>

{#if galat}<p class="text-sm text-red-700 mb-3" role="alert">{galat}</p>{/if}
{#if pesan}<p class="text-sm text-green-700 mb-3" role="status">{pesan}</p>{/if}
<div class="flex items-start justify-between gap-4 mb-3">
	<p class="text-sm max-w-[640px]" style="color:var(--muted)">
		Rekap dihitung sendiri setiap kali data berubah{rincian ? `, dirinci per ${rincian}` : ''}, lalu
		tampil di Indikator dan dasbor.
	</p>
	{#if !tampil}
		<div class="flex gap-2 shrink-0">
			<ImporIsian lembar={['Rekap']} {datasetId} onselesai={segarkan} />
			<Button varian="utama" onclick={() => (tampil = true)}>Tambah rekap</Button>
		</div>
	{/if}
</div>

{#if tampil}
	<form
		onsubmit={simpan}
		class="mb-4 rounded-lg border bg-white p-4 grid gap-3 text-sm max-w-[720px] sm:grid-cols-2"
		style="border-color:var(--border)"
	>
		<label class="flex flex-col gap-1 sm:col-span-2">
			<span class="font-medium">Yang dihitung</span>
			<select bind:value={f.jumlahkan} class="kotak">
				<option value="">Banyaknya baris</option>
				{#each angka as k (k.id)}<option value={String(k.id)}>Jumlah {k.name}</option>{/each}
			</select>
		</label>
		<label class="flex flex-col gap-1">
			<span class="font-medium">Hanya baris yang</span>
			<select bind:value={f.saring} onchange={gantiSaring} class="kotak">
				<option value="">Semua baris</option>
				{#each penyaring as k (k.id)}<option value={String(k.id)}>{k.name}</option>{/each}
			</select>
		</label>
		{#if disaring}
			<label class="flex flex-col gap-1">
				<span class="font-medium">berisi</span>
				<select bind:value={f.nilai} required class="kotak">
					<option value="" disabled>{isi.length ? 'Pilih' : 'Kolom ini belum berisi'}</option>
					{#if isi.length > 1 && isi.length <= MAKS_SEKALIGUS}
						<option value="*">Satu rekap untuk setiap isi ({isi.length})</option>
					{/if}
					{#each isi as [t, n] (t)}<option value={t}>{t} ({n} baris)</option>{/each}
				</select>
			</label>
		{/if}
		{#if !semua}
			<label class="flex flex-col gap-1 sm:col-span-2">
				<span class="font-medium">Nama</span>
				<input
					value={namaDiubah ? f.nama : usulan}
					oninput={(e) => {
						f.nama = e.currentTarget.value;
						namaDiubah = true;
					}}
					required
					class="kotak"
				/>
			</label>
		{/if}
		<div class="flex justify-end gap-2 sm:col-span-2">
			<Button onclick={() => (tampil = false)}>Batal</Button>
			<Button varian="utama" type="submit" disabled={proses}
				>{proses ? 'Menghitung…' : 'Buat rekap'}</Button
			>
		</div>
	</form>
{/if}

<ul class="rounded-lg border bg-white text-sm" style="border-color:var(--border)">
	{#each rekap as r (r.variable_id)}
		<li
			class="flex items-center justify-between gap-4 px-4 py-2.5 border-t first:border-t-0"
			style="border-color:var(--border)"
		>
			<div>
				<p class="font-medium">{r.name}</p>
				<p style="color:var(--muted)">{r.keterangan}{r.unit ? `. Satuan: ${r.unit}` : ''}</p>
			</div>
			<Button
				varian="teks"
				onclick={() => {
					arsip = r;
					dlgArsip = true;
				}}>Arsipkan</Button
			>
		</li>
	{:else}
		<li class="px-4 py-6 text-center" style="color:var(--muted)">Belum ada rekap.</li>
	{/each}
</ul>

<ConfirmDialog
	bind:terbuka={dlgArsip}
	judul="Arsipkan rekap?"
	pesan={`${arsip?.name ?? ''} dan indikatornya tidak ditampilkan lagi. Nilai yang sudah ada tetap tersimpan.`}
	labelKonfirmasi="Arsipkan"
	onkonfirmasi={async () => {
		if (arsip) await api.baris.arsipkanRekap(arsip.variable_id);
		await muat();
		await onberubah();
	}}
/>

<style>
	.kotak {
		width: 100%;
		border: 1px solid var(--border);
		border-radius: 0.25rem;
		padding: 0.375rem 0.5rem;
		background: #fff;
	}
</style>
