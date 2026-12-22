<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Formulir satu baris: tambah atau ubah. Mengubah selalu beralasan. -->
<script lang="ts">
	import { api, type BarisData, type Kolom } from '#lib/api';
	import { akibatPerbaikan } from '#lib/format-kualitas';
	import { numerik } from '#lib/format-baris';
	import Button from '#lib/ui/Button.svelte';

	let {
		datasetId,
		periode,
		status,
		kolom,
		baris,
		ontutup,
		onsimpan,
		onhapusorang
	}: {
		datasetId: number;
		periode: string;
		status: string;
		kolom: Kolom[];
		/** Null untuk baris baru. */
		baris: BarisData | null;
		ontutup: () => void;
		onsimpan: () => void | Promise<void>;
		onhapusorang: () => void;
	} = $props();

	const teks = (v: string | number | undefined) =>
		typeof v === 'number' ? String(v).replace('.', ',') : (v ?? '');
	// Dialog dipasang baru setiap dibuka, jadi isian awalnya cukup dibaca sekali.
	// svelte-ignore state_referenced_locally
	let isian = $state<Record<string, string>>(
		Object.fromEntries(kolom.map((k) => [k.id, teks(baris?.isi[k.id])]))
	);
	let pilihan = $state<Record<string, { id: number; label: string }[]>>({});
	let alasan = $state('');
	let galat = $state('');
	let proses = $state(false);
	const akibat = $derived(akibatPerbaikan(status));

	async function muatPilihan() {
		try {
			for (const k of kolom.filter((k) => k.list_id !== null)) {
				const semua = await api.acuan.isi(k.list_id!);
				pilihan[k.id] = semua
					.filter((b) =>
						k.list_level === 'desa'
							? b.jenis === 'desa' || b.jenis === 'kelurahan'
							: b.jenis === k.list_level
					)
					// Baris nonaktif hanya ditawarkan bila sedang dipakai baris ini.
					.filter((b) => b.valid_to === null || b.id === baris?.isi[k.id])
					.map((b) => ({ id: b.id, label: b.kecamatan ? `${b.nama}, ${b.kecamatan}` : b.nama }));
			}
		} catch (e) {
			galat = String(e);
		}
	}
	muatPilihan();

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		proses = true;
		galat = '';
		try {
			const nilai = Object.fromEntries(
				kolom.map((k) => [
					k.id,
					k.data_type === 'list' && isian[k.id] ? Number(isian[k.id]) : isian[k.id]
				])
			);
			await api.baris.simpan({
				dataset_id: datasetId,
				period_value: periode,
				id: baris?.id ?? null,
				nilai,
				alasan,
				buka_revisi: akibat !== null
			});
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
	aria-labelledby="judul-baris"
	class="rounded-lg p-0 w-[640px] max-w-[95vw] m-auto text-sm backdrop:bg-gray-900/40"
>
	<form onsubmit={simpan} class="flex flex-col max-h-[85vh]">
		<h2
			id="judul-baris"
			class="px-5 pt-4 pb-3 border-b text-base font-semibold"
			style="border-color:var(--border)"
		>
			{baris ? 'Ubah baris' : 'Tambah baris'}{periode ? `, periode ${periode}` : ''}
		</h2>
		<div class="px-5 py-4 overflow-y-auto grid gap-3 sm:grid-cols-2">
			{#each kolom as k (k.id)}
				<label class="flex flex-col gap-1">
					<span class="font-medium"
						>{k.name}{#if k.unit}<span class="font-normal" style="color:var(--muted)">
								({k.unit})</span
							>{/if}{#if k.role || k.is_required}<span style="color:var(--danger)">
								*</span
							>{/if}</span
					>
					{#if k.data_type === 'list'}
						<select bind:value={isian[k.id]} required={k.role !== null} class="kotak">
							<option value=""></option>
							{#each pilihan[k.id] ?? [] as p (p.id)}<option value={String(p.id)}>{p.label}</option
								>{/each}
						</select>
					{:else if k.data_type === 'boolean'}
						<select bind:value={isian[k.id]} class="kotak">
							<option value=""></option>
							<option>Ya</option>
							<option>Tidak</option>
						</select>
					{:else}
						<input
							type={k.data_type === 'date' ? 'date' : 'text'}
							inputmode={numerik(k) ? 'decimal' : undefined}
							bind:value={isian[k.id]}
							required={k.role !== null}
							class="kotak"
						/>
					{/if}
				</label>
			{/each}
			{#if baris}
				<label class="flex flex-col gap-1 sm:col-span-2">
					<span class="font-medium">Alasan perubahan</span>
					<textarea bind:value={alasan} rows="2" required class="kotak"></textarea>
					{#if kolom.some((k) => k.is_personal)}
						<span style="color:var(--muted)"
							>Jangan menulis nama atau NIP. Alasan tersimpan di riwayat.</span
						>
					{/if}
				</label>
			{/if}
			{#if akibat}
				<p class="rounded px-3 py-2 sm:col-span-2" style="background:#fffbeb;color:#92400e">
					{akibat}
				</p>
			{/if}
			{#if galat}<p class="text-red-700 sm:col-span-2" role="alert">{galat}</p>{/if}
		</div>
		<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
			{#if baris && kolom.some((k) => k.is_personal)}
				<div class="grow">
					<Button varian="teks" onclick={onhapusorang}>Hapus data orang ini</Button>
				</div>
			{/if}
			<Button onclick={ontutup}>Batal</Button>
			<Button varian="utama" type="submit" disabled={proses}
				>{proses ? 'Menyimpan…' : akibat ? 'Buka revisi dan simpan' : 'Simpan'}</Button
			>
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
