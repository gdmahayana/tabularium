<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Satu daftar acuan, misalnya wilayah atau OPD (docs/spec/daftar-acuan.md). -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import LencanaAcuan from '#lib/acuan/LencanaAcuan.svelte';
	import { untrack } from 'svelte';
	import { save } from '@tauri-apps/plugin-dialog';
	import { api, type BarisKelola, type DaftarAcuan } from '#lib/api';
	import {
		acuanBerisi,
		pilihanTujuan,
		ringkasAcuan,
		saringBaris,
		tampilKode
	} from '#lib/format-acuan';
	import { label } from '#lib/labels';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import DialogPerbarui from '#lib/acuan/DialogPerbarui.svelte';

	let semua = $state<DaftarAcuan[]>([]);
	const dipilih = $derived(Number(page.params.id));
	let isi = $state<BarisKelola[]>([]);
	let tujuan = $state<{ id: number; label: string }[]>([]);
	let memuat = $state(true);
	let cari = $state('');
	let nonaktif = $state(false);
	let belumTerhubung = $state(false);
	let pesan = $state('');
	let galat = $state('');

	let dlgPerbarui = $state(false);
	let dlgAktif = $state(false);
	let dlgHapus = $state(false);
	let dlgTujuan = $state(false);
	let tujuanBaru = $state('');
	let target = $state<BarisKelola | null>(null);

	let dialogUbah: HTMLDialogElement | undefined = $state();
	let dialogNama: HTMLDialogElement | undefined = $state();
	let namaBaru = $state('');
	let f = $state({ id: null as number | null, kode: '', nama: '', hubungan: '', alasan: '' });
	let fGalat = $state('');
	let proses = $state(false);

	const d = $derived(acuanBerisi(semua).find((x) => x.id === dipilih) ?? null);
	const wilayah = $derived(d?.kind === 'wilayah');
	const pilihan = $derived(d ? pilihanTujuan(semua, d.id) : []);
	const nilaiTujuan = $derived(d?.link_list_id ? `${d.link_list_id}:${d.link_level}` : '');
	const sebutanTujuan = $derived(
		pilihan.find((p) => p.nilai === nilaiTujuan)?.label ?? 'Terhubung'
	);
	const tampil = $derived(saringBaris(isi, cari, nonaktif, belumTerhubung && !!d?.link_list_id));
	const jumlahNonaktif = $derived(isi.filter((w) => w.valid_to).length);

	async function muat() {
		const id = dipilih;
		try {
			const hasil = await Promise.all([
				api.acuan.daftar(),
				api.acuan.isi(id),
				api.acuan.pilihanHubungan(id)
			]);
			// Pengguna bisa sudah berpindah ke daftar lain selama dimuat.
			if (id === dipilih) [semua, isi, tujuan] = hasil;
		} catch (e) {
			galat = String(e);
		} finally {
			memuat = false;
		}
	}
	$effect(() => {
		if (dipilih) untrack(muat);
	});

	/** Jalankan perubahan, lalu muat ulang. Galat ditulis di halaman. */
	async function jalankan(kerja: () => Promise<unknown>, hasil: string) {
		galat = pesan = '';
		try {
			await kerja();
			pesan = hasil;
		} catch (e) {
			galat = String(e);
		}
		await muat();
	}

	function buka(w: BarisKelola | null) {
		target = w;
		f = {
			id: w?.id ?? null,
			kode: tampilKode(w?.kode ?? null, wilayah),
			nama: w?.nama ?? '',
			hubungan: String(w?.hubungan_id ?? ''),
			alasan: ''
		};
		fGalat = '';
		dialogUbah?.showModal();
	}

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		if (!d) return;
		proses = true;
		fGalat = '';
		try {
			await api.acuan.simpanBaris({
				list_id: d.id,
				id: f.id,
				kode: f.kode,
				nama: f.nama,
				hubungan_id: f.hubungan ? Number(f.hubungan) : null,
				alasan: f.alasan
			});
			dialogUbah?.close();
			galat = '';
			pesan = `${f.nama} disimpan.`;
			await muat();
		} catch (err) {
			fGalat = String(err);
		} finally {
			proses = false;
		}
	}

	async function simpanNama(e: SubmitEvent) {
		e.preventDefault();
		if (!d) return;
		fGalat = '';
		try {
			await api.acuan.gantiNama(d.id, namaBaru);
			dialogNama?.close();
			await muat();
		} catch (err) {
			fGalat = String(err);
		}
	}

	function mintaAktif(w: BarisKelola) {
		target = w;
		dialogUbah?.close();
		dlgAktif = true;
	}

	function terapkanTujuan(nilai: string) {
		const [id, tingkat] = nilai ? nilai.split(':') : [null, null];
		const list = dipilih;
		return jalankan(
			() => api.acuan.aturTujuan(list, id ? Number(id) : null, tingkat ?? null),
			nilai ? 'Hubungan daftar disimpan. Sekarang isi tujuan setiap baris.' : 'Hubungan dilepas.'
		);
	}

	function gantiTujuan(el: HTMLSelectElement) {
		tujuanBaru = el.value;
		// Hubungan yang sudah diisi hilang bila tujuannya diganti, jadi tanyakan dulu.
		if (isi.some((w) => w.hubungan_id)) {
			el.value = nilaiTujuan;
			dlgTujuan = true;
		} else void terapkanTujuan(tujuanBaru);
	}

	async function unduh() {
		if (!d) return;
		galat = '';
		try {
			const path = await save({
				defaultPath: `daftar-${d.name.toLowerCase().replace(/[^a-z0-9]+/g, '-')}.xlsx`,
				filters: [{ name: 'Excel', extensions: ['xlsx'] }]
			});
			if (!path) return;
			await api.acuan.ekspor(d.id, path);
			pesan = `Daftar disimpan di ${path}.`;
		} catch (e) {
			galat = String(e);
		}
	}
</script>

<div class="p-6 max-w-[1040px] flex flex-col gap-4">
	<div>
		<a href="/katalog" class="text-sm" style="color:var(--muted)">← Katalog Data</a>
		{#if d}
			<h1 class="text-xl font-semibold mt-2 flex items-center gap-2">{d.name} <LencanaAcuan /></h1>
			<p class="text-sm mt-1" style="color:var(--muted)">
				{ringkasAcuan(d)}. Perubahan di sini berlaku di semua dataset yang memakainya.
			</p>
		{/if}
	</div>

	{#if pesan}<p role="status" class="text-sm" style="color:var(--success)">{pesan}</p>{/if}
	{#if galat}<p role="alert" class="text-sm" style="color:var(--danger)">{galat}</p>{/if}

	{#if !memuat && !d}
		<p class="text-sm">Daftar ini tidak ditemukan. Mungkin sudah dihapus.</p>
	{:else if d}
		<div class="flex flex-wrap items-end gap-3 text-sm">
			{#if !wilayah && pilihan.length > 0}
				<label class="flex flex-col gap-1">
					<span class="font-medium">Direkap per</span>
					<select class="kotak" value={nilaiTujuan} onchange={(e) => gantiTujuan(e.currentTarget)}>
						<option value="">Baris daftar ini saja</option>
						{#each pilihan as p (p.nilai)}<option value={p.nilai}>{p.label}</option>{/each}
					</select>
				</label>
			{/if}
			<div class="flex flex-wrap gap-2 ml-auto">
				<Button
					varian="teks"
					onclick={() => {
						namaBaru = d?.name ?? '';
						fGalat = '';
						dialogNama?.showModal();
					}}>Ganti nama daftar</Button
				>
				{#if d.dataset === 0 && d.id > 1 && !semua.some((x) => x.link_list_id === d.id)}
					<Button varian="teks" onclick={() => (dlgHapus = true)}>Hapus daftar</Button>
				{/if}
				<Button onclick={unduh}>Unduh Excel</Button>
				<Button onclick={() => (dlgPerbarui = true)}>Perbarui</Button>
				<Button varian="utama" onclick={() => buka(null)}>Tambah baris</Button>
			</div>
		</div>

		{#if d.belum_terhubung > 0}
			<p class="text-sm" style="color:#92400e">
				{d.belum_terhubung} baris belum dihubungkan, jadi hanya terhitung di totalnya. Isi satu per satu,
				atau unduh Excel, lengkapi kolom Terhubung ke, lalu pilih Perbarui.
			</p>
		{/if}

		<div class="flex flex-wrap items-center gap-3 text-sm">
			<input
				type="search"
				bind:value={cari}
				placeholder="Cari nama atau kode"
				aria-label="Cari nama atau kode"
				class="kotak w-56"
			/>
			{#if d.belum_terhubung > 0}
				<label class="flex items-center gap-2">
					<input type="checkbox" bind:checked={belumTerhubung} /> Hanya yang belum terhubung
				</label>
			{/if}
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
						{#if wilayah}<th scope="col" class="px-4 py-2 font-medium w-40">Tingkat</th>{/if}
						{#if d.link_list_id}
							<th scope="col" class="px-4 py-2 font-medium">{sebutanTujuan}</th>
						{/if}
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
							<td class="px-4 py-1.5 tabular-nums">{tampilKode(w.kode, wilayah) || '—'}</td>
							<td class="py-1.5 {wilayah && !kec ? 'pl-8 pr-4' : 'px-4'}">
								{w.nama}{#if w.valid_to}<span class="font-normal">
										(tidak berlaku sejak {w.valid_to})</span
									>{/if}
							</td>
							{#if wilayah}<td class="px-4 py-1.5">{label('tingkat_wilayah', w.jenis)}</td>{/if}
							{#if d.link_list_id}<td class="px-4 py-1.5">{w.hubungan ?? '—'}</td>{/if}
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
								>Tidak ada baris yang cocok.</td
							></tr
						>
					{/each}
				</tbody>
			</table>
		</div>

		<DialogPerbarui
			bind:terbuka={dlgPerbarui}
			daftar={d}
			onselesai={async (n) => {
				pesan = `${n} baris diperbarui.`;
				await muat();
			}}
		/>
	{/if}
</div>

<dialog
	bind:this={dialogUbah}
	aria-labelledby="judul-ubah-baris"
	class="rounded-lg p-5 w-[440px] max-w-[95vw] m-auto text-sm"
>
	<h2 id="judul-ubah-baris" class="text-base font-semibold mb-3">
		{f.id === null ? `Tambah ke daftar ${d?.name ?? ''}` : 'Ubah baris'}
	</h2>
	<form onsubmit={simpan} class="flex flex-col gap-3">
		<label class="flex flex-col gap-1">
			<span class="font-medium">Nama</span>
			<input bind:value={f.nama} class="kotak" required />
		</label>
		<label class="flex flex-col gap-1">
			<span class="font-medium">{wilayah ? 'Kode Kemendagri' : 'Kode (boleh kosong)'}</span>
			<input bind:value={f.kode} class="kotak" required={wilayah} />
			{#if wilayah}
				<span style="color:var(--muted)">Kecamatan 6 angka, desa atau kelurahan 10 angka.</span>
			{/if}
		</label>
		{#if d?.link_list_id}
			<label class="flex flex-col gap-1">
				<span class="font-medium">{sebutanTujuan}</span>
				<select bind:value={f.hubungan} class="kotak">
					<option value="">Belum dihubungkan</option>
					{#each tujuan as t (t.id)}<option value={String(t.id)}>{t.label}</option>{/each}
				</select>
			</label>
		{/if}
		<label class="flex flex-col gap-1">
			<span class="font-medium">Alasan</span>
			<input bind:value={f.alasan} placeholder="mis. Perubahan nama" class="kotak" required />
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
	bind:this={dialogNama}
	aria-labelledby="judul-nama-daftar"
	class="rounded-lg p-5 w-[400px] max-w-[95vw] m-auto text-sm"
>
	<h2 id="judul-nama-daftar" class="text-base font-semibold mb-3">Ganti nama daftar</h2>
	<form onsubmit={simpanNama} class="flex flex-col gap-3">
		<input bind:value={namaBaru} aria-label="Nama daftar" class="kotak" required />
		{#if fGalat}<p role="alert" style="color:var(--danger)">{fGalat}</p>{/if}
		<div class="flex justify-end gap-2">
			<Button onclick={() => dialogNama?.close()}>Batal</Button>
			<Button varian="utama" type="submit">Simpan</Button>
		</div>
	</form>
</dialog>

<ConfirmDialog
	bind:terbuka={dlgAktif}
	judul={target?.valid_to
		? `Aktifkan lagi ${target.nama}?`
		: `Tandai ${target?.nama ?? ''} tidak berlaku?`}
	pesan={target?.valid_to
		? 'Baris ini kembali muncul di templat, impor, dan pemeriksaan data.'
		: 'Baris ini tidak lagi muncul di templat, impor, dan pemeriksaan data. Data lamanya tetap tersimpan.'}
	labelKonfirmasi={target?.valid_to ? 'Aktifkan' : 'Tandai tidak berlaku'}
	mintaAlasan
	onkonfirmasi={async (alasan) => {
		const t = target;
		if (t)
			await jalankan(
				() => api.acuan.aturAktif(t.id, t.valid_to !== null, alasan),
				`${t.nama} ${t.valid_to ? 'berlaku lagi' : 'ditandai tidak berlaku'}.`
			);
	}}
/>

<ConfirmDialog
	bind:terbuka={dlgTujuan}
	judul="Ganti rekap daftar ini?"
	pesan="Hubungan yang sudah diisi di setiap baris akan dikosongkan, karena tujuannya berbeda."
	labelKonfirmasi="Ganti"
	onkonfirmasi={() => terapkanTujuan(tujuanBaru)}
/>

<ConfirmDialog
	bind:terbuka={dlgHapus}
	judul="Hapus daftar {d?.name ?? ''}?"
	pesan="Daftar ini belum dipakai dataset mana pun. Semua barisnya ikut terhapus."
	labelKonfirmasi="Hapus"
	bahaya
	onkonfirmasi={async () => {
		await api.acuan.hapus(dipilih);
		await goto('/katalog');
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
