<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Kolom baru atau ubah kolom pada dataset baris bebas. -->
<script lang="ts">
	import { api, type DaftarAcuan, type Kolom } from '#lib/api';
	import { kodeTipe, pilihanTipe, uraiTipe } from '#lib/format-baris';
	import Button from '#lib/ui/Button.svelte';

	let {
		datasetId,
		kolom,
		daftar,
		ontutup,
		onsimpan
	}: {
		datasetId: number;
		/** Null untuk kolom baru. */
		kolom: Kolom | null;
		daftar: DaftarAcuan[];
		ontutup: () => void;
		onsimpan: () => void | Promise<void>;
	} = $props();

	// Dialog dipasang baru setiap dibuka, jadi isian awalnya cukup dibaca sekali.
	// svelte-ignore state_referenced_locally
	let f = $state({
		nama: kolom?.name ?? '',
		tipe: kolom ? kodeTipe(kolom) : 'text',
		satuan: kolom?.unit ?? '',
		definisi: kolom?.definition ?? '',
		wajib: kolom?.is_required ?? false,
		pengenal: kolom?.role === 'key',
		pribadi: kolom?.is_personal ?? false
	});
	let galat = $state('');
	let proses = $state(false);
	const angka = $derived(f.tipe === 'integer' || f.tipe === 'decimal');
	const bolehPengenal = $derived(f.tipe === 'text' || f.tipe === 'integer');

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		proses = true;
		galat = '';
		try {
			await api.baris.simpanKolom([
				{
					id: kolom?.id,
					dataset_id: datasetId,
					name: f.nama,
					definition: f.definisi || null,
					unit: angka ? f.satuan || null : null,
					is_required: f.wajib,
					is_key: bolehPengenal && f.pengenal,
					is_personal: f.pribadi,
					...uraiTipe(f.tipe)
				}
			]);
			await onsimpan();
			ontutup();
		} catch (err) {
			galat = String(err);
		} finally {
			proses = false;
		}
	}

	const buka = (d: HTMLDialogElement) => d.showModal();
</script>

<dialog
	{@attach buka}
	onclose={ontutup}
	aria-labelledby="judul-kolom"
	class="rounded-lg p-5 w-[480px] max-w-[95vw] m-auto text-sm backdrop:bg-gray-900/40"
>
	<h2 id="judul-kolom" class="text-base font-semibold mb-3">
		{kolom ? `Ubah kolom ${kolom.name}` : 'Kolom baru'}
	</h2>
	<form onsubmit={simpan} class="flex flex-col gap-3">
		<label class="flex flex-col gap-1">
			<span class="font-medium">Nama</span>
			<input bind:value={f.nama} required class="kotak" placeholder="mis. Kondisi" />
		</label>
		{#if kolom?.role !== 'group'}
			<label class="flex flex-col gap-1">
				<span class="font-medium">Isinya</span>
				<select bind:value={f.tipe} class="kotak">
					{#each pilihanTipe(daftar) as t (t.nilai)}<option value={t.nilai}>{t.label}</option
						>{/each}
				</select>
			</label>
		{/if}
		{#if angka}
			<label class="flex flex-col gap-1">
				<span class="font-medium">Satuan</span>
				<input bind:value={f.satuan} class="kotak" placeholder="mis. rupiah, m²" />
			</label>
		{/if}
		<label class="flex flex-col gap-1">
			<span class="font-medium">Definisi</span>
			<textarea bind:value={f.definisi} rows="2" class="kotak"></textarea>
		</label>
		{#if kolom?.role !== 'group'}
			<label class="flex items-center gap-2">
				<input type="checkbox" bind:checked={f.wajib} /> Wajib diisi di setiap baris
			</label>
		{/if}
		{#if bolehPengenal}
			<label class="flex items-start gap-2">
				<input type="checkbox" bind:checked={f.pengenal} class="mt-1" />
				<span
					>Pengenal baris
					<span class="block" style="color:var(--muted)"
						>Isinya tidak boleh kembar, misalnya nomor register. Dengan pengenal, impor ulang
						memperbarui baris yang sama.</span
					></span
				>
			</label>
		{/if}
		{#if kolom?.role !== 'group'}
			<label class="flex items-start gap-2">
				<input type="checkbox" bind:checked={f.pribadi} class="mt-1" />
				<span
					>Data pribadi
					<span class="block" style="color:var(--muted)"
						>Untuk isi yang mengenali orang, misalnya nama dan NIP. Isinya hanya tampil di tabel
						ini, dan datasetnya menjadi Terbatas.{#if f.pribadi && !kolom?.is_personal}
							Tanda ini tidak bisa dicabut setelah kolomnya berisi.{/if}</span
					></span
				>
			</label>
		{/if}
		{#if galat}<p role="alert" style="color:var(--danger)">{galat}</p>{/if}
		<div class="flex justify-end gap-2">
			<Button onclick={ontutup}>Batal</Button>
			<Button varian="utama" type="submit" disabled={proses}>Simpan</Button>
		</div>
	</form>
</dialog>

<style>
	.kotak {
		width: 100%;
		border: 1px solid var(--border);
		border-radius: 0.25rem;
		padding: 0.375rem 0.5rem;
		background: #fff;
	}
</style>
