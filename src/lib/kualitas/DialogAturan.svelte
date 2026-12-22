<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Tambah aturan silang, atau ubah isian aturan yang ada. Dipasang hanya saat terbuka. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { api, type Aturan, type JenisAcuan, type JenisAturan, type Variable } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import { bacaAngka } from '#lib/format-kualitas';

	let {
		datasetId,
		aturan,
		ontutup,
		onsimpan
	}: {
		datasetId: number;
		aturan: Aturan | null;
		ontutup: () => void;
		onsimpan: () => Promise<void>;
	} = $props();

	type Operan = { type: 'variable' | 'indicator'; id: number };
	const JENIS_BARU: { nilai: JenisAturan; label: string }[] = [
		{ nilai: 'cross_check', label: 'Dua data harus sama' },
		{ nilai: 'sum_equals', label: 'Total sama dengan jumlah rincian' },
		{ nilai: 'ratio_bound', label: 'Bagian tidak melebihi keseluruhan' }
	];
	const CAKUPAN_WILAYAH = [
		{ nilai: 'desa_kelurahan', label: 'Semua desa dan kelurahan' },
		{ nilai: 'desa', label: 'Semua desa (tanpa kelurahan)' },
		{ nilai: 'kecamatan', label: 'Semua kecamatan' },
		{ nilai: 'kabupaten', label: 'Kabupaten' }
	];
	let acuan = $state<JenisAcuan>('wilayah');
	const CAKUPAN = $derived(
		acuan === 'wilayah'
			? CAKUPAN_WILAYAH
			: acuan === 'umum'
				? [{ nilai: 'item', label: 'Semua baris di daftar' }]
				: [{ nilai: 'total', label: 'Nilai keseluruhan' }]
	);

	// Komponen dipasang ulang setiap dibuka, jadi nilai awal cukup dibaca sekali.
	// svelte-ignore state_referenced_locally
	const awal = aturan;
	const p = (awal?.params ?? {}) as Record<string, unknown>;
	const angkaTeks = (n: unknown) => (typeof n === 'number' ? String(n).replace('.', ',') : '');
	const kodeOperan = (o: unknown) => {
		const x = o as Operan | undefined;
		return x ? `${x.type}:${x.id}` : '';
	};

	let jenis = $state<JenisAturan>(awal?.kind ?? 'cross_check');
	let tingkat = $state<'warning' | 'fail'>(awal?.severity ?? 'fail');
	let alasan = $state('');
	let units = $state(String(p.units ?? 'desa_kelurahan'));
	let min = $state(angkaTeks(p.min));
	let max = $state(angkaTeks(p.max));
	let batas = $state(angkaTeks(p.max_change_pct));
	let total = $state(Number(p.total ?? 0));
	let rincian = $state<number[]>((p.parts as number[]) ?? []);
	let num = $state(Number(p.num ?? 0));
	let den = $state(Number(p.den ?? 0));
	let kiri = $state(kodeOperan(p.left));
	let kanan = $state(kodeOperan(p.right));
	let level = $state(String(p.level ?? 'kabupaten'));
	let toleransi = $state(angkaTeks(p.tolerance ?? 0));

	let dialog: HTMLDialogElement | undefined = $state();
	let variabel = $state<Variable[]>([]);
	let lain = $state<{ nama: string; variabel: Variable[] }[]>([]);
	let indikator = $state<{ id: number; name: string }[]>([]);
	let galat = $state('');
	let proses = $state(false);
	const angkaSaja = $derived(
		variabel.filter((v) => v.data_type === 'integer' || v.data_type === 'decimal')
	);

	onMount(async () => {
		dialog?.showModal();
		try {
			const [ds, ind] = await Promise.all([api.dataset.daftar(), api.indicator.daftar()]);
			indikator = ind;
			variabel = await api.variable.daftar(datasetId);
			acuan = ds.find((d) => d.id === datasetId)?.list_kind ?? 'wilayah';
			if (acuan !== 'wilayah' && !awal) level = 'total';
			lain = await Promise.all(
				ds
					.filter((d) => d.id !== datasetId)
					.map(async (d) => ({ nama: d.name, variabel: await api.variable.daftar(d.id) }))
			);
		} catch (e) {
			galat = String(e);
		}
	});

	function angka(teks: string, nama: string): number | null {
		if (teks.trim() === '') return null;
		const n = bacaAngka(teks);
		if (n === null) throw new Error(`${nama} harus berupa angka.`);
		return n;
	}

	function operan(kode: string): Operan {
		const [type, id] = kode.split(':');
		return { type: type as Operan['type'], id: Number(id) };
	}

	function isian(): Record<string, unknown> {
		switch (jenis) {
			case 'coverage':
				return { units };
			case 'validity':
				return { min: angka(min, 'Batas bawah'), max: angka(max, 'Batas atas') };
			case 'period_change':
				return { max_change_pct: angka(batas, 'Batas perubahan') };
			case 'sum_equals':
				return { total, parts: rincian, tolerance: angka(toleransi, 'Toleransi') ?? 0 };
			case 'ratio_bound':
				return { num, den };
			case 'cross_check':
				return {
					left: operan(kiri),
					right: operan(kanan),
					level,
					tolerance: angka(toleransi, 'Toleransi') ?? 0
				};
			default:
				return {};
		}
	}

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		proses = true;
		galat = '';
		try {
			await api.kualitas.simpanAturan({
				id: awal?.id ?? null,
				dataset_id: datasetId,
				kind: jenis,
				variable_id: awal?.variable_id ?? null,
				params: isian(),
				severity: tingkat,
				reason: alasan.trim() || null
			});
			await onsimpan();
			ontutup();
		} catch (err) {
			galat = err instanceof Error ? err.message : String(err);
		} finally {
			proses = false;
		}
	}
</script>

{#snippet pilihVariabel(daftar: Variable[])}
	<option value={0} disabled>Pilih variabel</option>
	{#each daftar as v (v.id)}<option value={v.id}>{v.name}</option>{/each}
{/snippet}

{#snippet pilihOperan()}
	<option value="" disabled>Pilih data</option>
	<optgroup label="Variabel dataset ini">
		{#each variabel as v (v.id)}<option value="variable:{v.id}">{v.name}</option>{/each}
	</optgroup>
	<optgroup label="Indikator">
		{#each indikator as i (i.id)}<option value="indicator:{i.id}">{i.name} (indikator)</option
			>{/each}
	</optgroup>
	{#each lain as d (d.nama)}
		<optgroup label="Dataset {d.nama}">
			{#each d.variabel as v (v.id)}<option value="variable:{v.id}">{v.name} ({d.nama})</option
				>{/each}
		</optgroup>
	{/each}
{/snippet}

<dialog
	bind:this={dialog}
	aria-labelledby="judul-dlg-aturan"
	class="rounded-lg p-0 w-[560px] max-w-[95vw] m-auto backdrop:bg-gray-900/40"
	onclose={ontutup}
>
	<form class="flex flex-col text-sm" onsubmit={simpan}>
		<h2
			id="judul-dlg-aturan"
			class="px-5 pt-4 pb-3 border-b text-base font-semibold"
			style="border-color:var(--border)"
		>
			{awal ? awal.judul : 'Tambah aturan'}
		</h2>
		<div class="px-5 py-4 flex flex-col gap-3 isian">
			{#if !awal}
				<label
					>Jenis aturan
					<select bind:value={jenis}>
						{#each JENIS_BARU as j (j.nilai)}<option value={j.nilai}>{j.label}</option>{/each}
					</select></label
				>
			{/if}
			{#if jenis === 'cross_check'}
				<label
					>Data pertama
					<select required bind:value={kiri}>{@render pilihOperan()}</select></label
				>
				<label
					>Harus sama dengan
					<select required bind:value={kanan}>{@render pilihOperan()}</select></label
				>
				<label
					>Dibandingkan per
					<select bind:value={level}>
						{#if acuan === 'wilayah'}
							<option value="kabupaten">Kabupaten (totalnya)</option>
							<option value="kecamatan">Kecamatan</option>
							<option value="desa">Desa dan kelurahan</option>
						{:else}
							<option value="total">Totalnya</option>
							{#if acuan === 'umum'}<option value="item">Setiap baris</option>{/if}
						{/if}
					</select></label
				>
			{:else if jenis === 'sum_equals'}
				<label
					>Total
					<select required bind:value={total}>{@render pilihVariabel(angkaSaja)}</select></label
				>
				<fieldset class="flex flex-col gap-1">
					<legend class="font-medium mb-1">Rincian yang dijumlahkan</legend>
					{#each angkaSaja.filter((v) => v.id !== total) as v (v.id)}
						<span class="flex items-center gap-2"
							><input type="checkbox" id="r-{v.id}" value={v.id} bind:group={rincian} />
							<label for="r-{v.id}" class="biasa">{v.name}</label></span
						>
					{/each}
				</fieldset>
			{:else if jenis === 'ratio_bound'}
				<label
					>Bagian
					<select required bind:value={num}>{@render pilihVariabel(angkaSaja)}</select></label
				>
				<label
					>Tidak boleh melebihi
					<select required bind:value={den}>{@render pilihVariabel(angkaSaja)}</select></label
				>
			{:else if jenis === 'coverage'}
				<label
					>Baris yang harus punya data
					<select bind:value={units}>
						{#each CAKUPAN as c (c.nilai)}<option value={c.nilai}>{c.label}</option>{/each}
					</select></label
				>
			{:else if jenis === 'validity'}
				<div class="grid grid-cols-2 gap-3">
					<label>Batas bawah <input inputmode="decimal" bind:value={min} /></label>
					<label>Batas atas <input inputmode="decimal" bind:value={max} /></label>
				</div>
			{:else if jenis === 'period_change'}
				<label
					>Batas perubahan dari periode lalu (persen)
					<input required inputmode="decimal" bind:value={batas} /></label
				>
			{/if}
			{#if jenis === 'cross_check' || jenis === 'sum_equals'}
				<label
					>Selisih yang masih diterima
					<input inputmode="decimal" bind:value={toleransi} /></label
				>
			{/if}
			<label
				>Bila tidak terpenuhi
				<select bind:value={tingkat}>
					<option value="fail">Galat: harus diperbaiki</option>
					<option value="warning">Peringatan: cukup diberi catatan</option>
				</select></label
			>
			{#if awal}
				<label
					>Alasan mengubah aturan
					<textarea required rows="2" bind:value={alasan}></textarea></label
				>
			{/if}
			{#if galat}<p class="text-red-700" role="alert">{galat}</p>{/if}
		</div>
		<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
			<Button onclick={ontutup}>Batal</Button>
			<Button varian="utama" type="submit" disabled={proses}
				>{proses ? 'Menyimpan…' : 'Simpan'}</Button
			>
		</div>
	</form>
</dialog>

<style>
	.isian label:not(.biasa) {
		display: flex;
		flex-direction: column;
		gap: 0.25rem;
		font-weight: 500;
	}
	.isian :is(select, textarea, input:not([type='checkbox'])) {
		border: 1px solid var(--border);
		border-radius: var(--radius);
		padding: 0.375rem 0.5rem;
		font-weight: 400;
		background: var(--surface);
	}
</style>
