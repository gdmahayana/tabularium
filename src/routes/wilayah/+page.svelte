<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Wilayah sebagai dataset: lihat, ubah, perbarui dari rujukan atau berkas (docs/spec/wilayah.md). -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { save } from '@tauri-apps/plugin-dialog';
	import { api, type Wilayah } from '#lib/api';
	import { daerah, muatDaerah } from '#lib/daerah.svelte';
	import { kodeBertitik, ringkasIsi, saringWilayah } from '#lib/format-wilayah';
	import { label } from '#lib/labels';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import DialogPerbarui from '#lib/wilayah/DialogPerbarui.svelte';
	import PilihDaerah from '#lib/wilayah/PilihDaerah.svelte';

	let daftar = $state<Wilayah[]>([]);
	let cari = $state('');
	let kecamatan = $state('');
	let nonaktif = $state(false);
	let pesan = $state('');
	let galat = $state('');

	let dlgPerbarui = $state(false);
	let dlgAktif = $state(false);
	let target = $state<Wilayah | null>(null);

	let dialogUbah: HTMLDialogElement | undefined = $state();
	let f = $state<{ id: number | null; kode: string; nama: string; alasan: string }>({
		id: null,
		kode: '',
		nama: '',
		alasan: ''
	});
	let fGalat = $state('');
	let proses = $state(false);

	let dialogGanti: HTMLDialogElement | undefined = $state();
	let gantiTerbuka = $state(false);
	let instansi = $state(daerah.profil?.instansi ?? '');
	let singkatan = $state(daerah.profil?.singkatan ?? '');

	const p = $derived(daerah.profil);
	const tampil = $derived(saringWilayah(daftar, cari, kecamatan, nonaktif));
	const namaKecamatan = $derived(
		daftar.filter((w) => w.jenis === 'kecamatan' && !w.valid_to).map((w) => w.nama)
	);
	const jumlahNonaktif = $derived(daftar.filter((w) => w.valid_to).length);
	const instansiBerubah = $derived(instansi !== p?.instansi || singkatan !== p?.singkatan);

	async function muat() {
		try {
			daftar = await api.wilayah.daftar();
			await muatDaerah();
		} catch (e) {
			galat = String(e);
		}
	}
	onMount(muat);

	function buka(w: Wilayah | null) {
		target = w;
		f = { id: w?.id ?? null, kode: kodeBertitik(w?.kode ?? null), nama: w?.nama ?? '', alasan: '' };
		fGalat = '';
		dialogUbah?.showModal();
	}

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		proses = true;
		fGalat = '';
		try {
			await api.wilayah.simpan({ ...f });
			dialogUbah?.close();
			pesan = `${f.nama} disimpan.`;
			await muat();
		} catch (err) {
			fGalat = String(err);
		} finally {
			proses = false;
		}
	}

	function mintaAktif(w: Wilayah) {
		target = w;
		dialogUbah?.close();
		dlgAktif = true;
	}

	async function aturAktif(alasan: string) {
		if (!target) return;
		await api.wilayah.aturAktif(target.id, target.valid_to !== null, alasan);
		pesan = `${target.nama} ${target.valid_to ? 'berlaku lagi' : 'ditandai tidak berlaku'}.`;
		await muat();
	}

	async function unduh() {
		galat = '';
		try {
			const path = await save({
				defaultPath: `wilayah-${p?.kode ?? 'daerah'}.xlsx`,
				filters: [{ name: 'Excel', extensions: ['xlsx'] }]
			});
			if (!path) return;
			await api.wilayah.ekspor(path);
			pesan = `Daftar wilayah disimpan di ${path}.`;
		} catch (e) {
			galat = String(e);
		}
	}

	async function simpanInstansi(e: SubmitEvent) {
		e.preventDefault();
		galat = '';
		try {
			await api.daerah.simpanInstansi(instansi, singkatan);
			await muatDaerah();
			instansi = daerah.profil?.instansi ?? '';
			singkatan = daerah.profil?.singkatan ?? '';
			pesan = 'Nama instansi disimpan. Metadata yang sudah terisi tidak berubah.';
		} catch (err) {
			galat = String(err);
		}
	}
</script>

{#if p}
	<div class="p-6 max-w-[960px] flex flex-col gap-5">
		<div class="flex flex-wrap items-start justify-between gap-4">
			<div>
				<h1 class="text-xl font-semibold">{p.nama_lengkap}</h1>
				<p class="text-sm mt-1" style="color:var(--muted)">
					{p.provinsi ? `Provinsi ${p.provinsi}. ` : ''}{ringkasIsi(p)}.
				</p>
				{#if p.sumber}<p class="text-xs mt-1" style="color:var(--muted)">
						Sumber: {p.sumber}
					</p>{/if}
			</div>
			<div class="flex flex-wrap gap-2">
				{#if p.bisa_diganti}
					<Button
						onclick={() => {
							gantiTerbuka = true;
							dialogGanti?.showModal();
						}}>Ganti daerah</Button
					>
				{/if}
				<Button onclick={unduh}>Unduh Excel</Button>
				<Button onclick={() => (dlgPerbarui = true)}>Perbarui</Button>
				<Button varian="utama" onclick={() => buka(null)}>Tambah wilayah</Button>
			</div>
		</div>

		{#if pesan}<p role="status" class="text-sm" style="color:var(--success)">{pesan}</p>{/if}
		{#if galat}<p role="alert" class="text-sm" style="color:var(--danger)">{galat}</p>{/if}

		<div class="flex flex-wrap items-center gap-3 text-sm">
			<input
				type="search"
				bind:value={cari}
				placeholder="Cari nama atau kode"
				aria-label="Cari nama atau kode"
				class="kotak w-56"
			/>
			<select bind:value={kecamatan} aria-label="Kecamatan" class="kotak">
				<option value="">Semua kecamatan</option>
				{#each namaKecamatan as k (k)}<option value={k}>{k}</option>{/each}
			</select>
			{#if jumlahNonaktif > 0}
				<label class="flex items-center gap-2">
					<input type="checkbox" bind:checked={nonaktif} />
					Tampilkan yang tidak berlaku ({jumlahNonaktif})
				</label>
			{/if}
		</div>

		<div
			class="rounded-lg border overflow-x-auto"
			style="border-color:var(--border);background:var(--surface)"
		>
			<table class="w-full text-sm">
				<thead>
					<tr class="text-left">
						<th scope="col" class="px-4 py-2 font-medium w-40">Kode</th>
						<th scope="col" class="px-4 py-2 font-medium">Nama</th>
						<th scope="col" class="px-4 py-2 font-medium w-40">Tingkat</th>
						<th scope="col" class="px-4 py-2 w-28"><span class="sr-only">Tindakan</span></th>
					</tr>
				</thead>
				<tbody>
					{#each tampil as w (w.id)}
						{@const kec = w.jenis === 'kecamatan'}
						<tr
							class="border-t {kec ? 'font-medium' : ''}"
							style="border-color:var(--border);{kec ? 'background:var(--bg);' : ''}{w.valid_to
								? 'color:var(--muted)'
								: ''}"
						>
							<td class="px-4 py-1.5 tabular-nums">{kodeBertitik(w.kode)}</td>
							<td class="py-1.5 {kec ? 'px-4' : 'pl-8 pr-4'}">
								{w.nama}{#if w.valid_to}<span class="font-normal">
										(tidak berlaku sejak {w.valid_to})</span
									>{/if}
							</td>
							<td class="px-4 py-1.5">{label('tingkat_wilayah', w.jenis)}</td>
							<td class="px-4 py-1 text-right">
								{#if w.valid_to}
									<Button varian="teks" onclick={() => mintaAktif(w)}>Aktifkan</Button>
								{:else}
									<Button varian="teks" onclick={() => buka(w)} aria-label="Ubah {w.nama}"
										>Ubah</Button
									>
								{/if}
							</td>
						</tr>
					{:else}
						<tr
							><td colspan="4" class="px-4 py-6 text-center" style="color:var(--muted)"
								>Tidak ada wilayah yang cocok.</td
							></tr
						>
					{/each}
				</tbody>
			</table>
		</div>

		<form onsubmit={simpanInstansi} class="flex flex-wrap items-end gap-3 text-sm">
			<label class="flex flex-col gap-1 grow">
				<span class="font-medium">Nama instansi</span>
				<input bind:value={instansi} class="kotak" required />
			</label>
			<label class="flex flex-col gap-1 w-32">
				<span class="font-medium">Singkatan</span>
				<input bind:value={singkatan} class="kotak" required />
			</label>
			<Button type="submit" disabled={!instansiBerubah}>Simpan</Button>
		</form>
	</div>
{/if}

<dialog
	bind:this={dialogUbah}
	aria-labelledby="judul-ubah-wilayah"
	class="rounded-lg p-5 w-[440px] max-w-[95vw] m-auto text-sm"
>
	<h2 id="judul-ubah-wilayah" class="text-base font-semibold mb-3">
		{f.id === null ? 'Tambah wilayah' : 'Ubah wilayah'}
	</h2>
	<form onsubmit={simpan} class="flex flex-col gap-3">
		<label class="flex flex-col gap-1">
			<span class="font-medium">Nama</span>
			<input bind:value={f.nama} class="kotak" required />
		</label>
		<label class="flex flex-col gap-1">
			<span class="font-medium">Kode Kemendagri</span>
			<input bind:value={f.kode} class="kotak" required />
			<span style="color:var(--muted)">Kecamatan 6 angka, desa atau kelurahan 10 angka.</span>
		</label>
		<label class="flex flex-col gap-1">
			<span class="font-medium">Alasan</span>
			<input
				bind:value={f.alasan}
				placeholder="mis. Perda perubahan nama desa"
				class="kotak"
				required
			/>
		</label>
		{#if fGalat}<p role="alert" style="color:var(--danger)">{fGalat}</p>{/if}
		<div class="flex items-center justify-between gap-2 mt-1">
			<div>
				{#if target && f.id !== null}
					<Button varian="teks" onclick={() => target && mintaAktif(target)}
						>Tandai tidak berlaku</Button
					>
				{/if}
			</div>
			<div class="flex gap-2">
				<Button onclick={() => dialogUbah?.close()}>Batal</Button>
				<Button varian="utama" type="submit" disabled={proses}>Simpan</Button>
			</div>
		</div>
	</form>
</dialog>

<dialog
	bind:this={dialogGanti}
	onclose={() => (gantiTerbuka = false)}
	aria-labelledby="judul-ganti-daerah"
	class="rounded-lg p-5 w-[520px] max-w-[95vw] m-auto"
>
	<div class="flex items-center justify-between mb-3">
		<h2 id="judul-ganti-daerah" class="text-base font-semibold">Ganti daerah</h2>
		<Button varian="teks" onclick={() => dialogGanti?.close()}>Tutup</Button>
	</div>
	{#if gantiTerbuka}
		<PilihDaerah
			onselesai={async () => {
				dialogGanti?.close();
				await muat();
				instansi = daerah.profil?.instansi ?? '';
				singkatan = daerah.profil?.singkatan ?? '';
				pesan = `Daerah diganti ke ${daerah.profil?.nama_lengkap ?? ''}.`;
			}}
		/>
	{/if}
</dialog>

<DialogPerbarui
	bind:terbuka={dlgPerbarui}
	onselesai={async (n) => {
		pesan = `${n} wilayah diperbarui.`;
		await muat();
	}}
/>

<ConfirmDialog
	bind:terbuka={dlgAktif}
	judul={target?.valid_to
		? `Aktifkan lagi ${target.nama}?`
		: `Tandai ${target?.nama ?? ''} tidak berlaku?`}
	pesan={target?.valid_to
		? 'Wilayah ini kembali muncul di template, impor, dan pemeriksaan data.'
		: 'Wilayah ini tidak lagi muncul di template, impor, dan pemeriksaan data. Data lamanya tetap tersimpan.'}
	labelKonfirmasi={target?.valid_to ? 'Aktifkan' : 'Tandai tidak berlaku'}
	mintaAlasan
	onkonfirmasi={aturAktif}
/>

<style>
	.kotak {
		border: 1px solid var(--border);
		border-radius: 0.25rem;
		padding: 0.375rem 0.5rem;
		background: #fff;
	}
</style>
