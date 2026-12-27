<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Nama, daerah, jabatan penyetuju, dan kop instansi (docs/spec/profil-instansi.md). -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { api, type ProfilInstansi } from '#lib/api';
	import { jagaIsian } from '#lib/belum-simpan.svelte';
	import { kopDari, PROFIL_KOSONG } from '#lib/format-profil';
	import { muatProfil, profil } from '#lib/profil.svelte';
	import Button from '#lib/ui/Button.svelte';
	import Isian from '#lib/ui/Isian.svelte';

	let f = $state<ProfilInstansi | null>(null);
	let galat = $state('');
	let pesan = $state('');
	let proses = $state(false);

	/** Isi terakhir yang tersimpan, untuk tahu ada yang belum disimpan. */
	let tersimpan = '';
	const sidik = () => JSON.stringify(f);
	jagaIsian(() => f !== null && sidik() !== tersimpan);

	const kop = $derived(f ? kopDari(f) : null);
	/** Yang tercetak bila isian khususnya dikosongkan. */
	const bawaan = $derived(
		f ? kopDari({ ...f, letterhead_1: '', letterhead_2: '', publisher: '' }) : null
	);

	function salin() {
		const kunci = Object.keys(PROFIL_KOSONG) as (keyof ProfilInstansi)[];
		f = Object.fromEntries(kunci.map((k) => [k, profil[k]])) as unknown as ProfilInstansi;
		tersimpan = sidik();
	}

	onMount(async () => {
		try {
			await muatProfil();
			salin();
		} catch (e) {
			galat = String(e);
		}
	});

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		if (!f) return;
		proses = true;
		galat = '';
		pesan = '';
		try {
			await api.profil.simpan(f);
			await muatProfil(true);
			salin();
			pesan = 'Profil instansi tersimpan.';
		} catch (err) {
			galat = String(err);
		} finally {
			proses = false;
		}
	}

	function gantiLogo(e: Event) {
		const berkas = (e.currentTarget as HTMLInputElement).files?.[0];
		if (!berkas) return;
		const r = new FileReader();
		r.onload = () => {
			if (f) f.logo = String(r.result);
		};
		r.onerror = () => (galat = 'Gambar logo tidak terbaca. Pilih berkas lain.');
		r.readAsDataURL(berkas);
	}
</script>

<div class="p-6 max-w-[820px] flex flex-col gap-5">
	<div>
		<h1 class="text-xl font-semibold mb-1">Profil instansi</h1>
		<p class="text-sm" style="color:var(--muted)">
			Diisi sekali. Dipakai untuk isian awal kegiatan dan persetujuan, judul, dan kop publikasi.
		</p>
	</div>

	{#if f && kop && bawaan}
		<form class="flex flex-col gap-6" onsubmit={simpan}>
			<section class="grid grid-cols-2 gap-4" aria-labelledby="pi-instansi">
				<h2 id="pi-instansi" class="col-span-full font-semibold -mb-2">Instansi</h2>
				<Isian label="Nama instansi" wajib bind:nilai={f.name} contoh="mis. Dinas Kesehatan" />
				<Isian label="Nama singkat" bind:nilai={f.short_name} contoh="mis. Dinkes" />
				<Isian label="Daerah" wajib bind:nilai={f.region} contoh="mis. Kabupaten Contoh" />
				<Isian
					label="Jabatan penyetuju data"
					bind:nilai={f.approver_position}
					contoh="mis. Sekretaris Dinas"
				/>
			</section>

			<section class="grid grid-cols-2 gap-4" aria-labelledby="pi-kop">
				<h2 id="pi-kop" class="col-span-full font-semibold -mb-2">Kop publikasi</h2>
				<div
					class="col-span-full rounded border bg-white px-4 py-3 flex items-center gap-4"
					style="border-color:var(--border)"
					role="group"
					aria-label="Contoh kop"
				>
					{#if kop.logo}
						<img src={kop.logo} alt="Logo" class="w-14 h-14 object-contain shrink-0" />
					{/if}
					<div class="flex-1 min-w-0 text-center">
						<div class="text-sm">{kop.baris1}</div>
						<div class="font-bold">{kop.baris2}</div>
						{#if kop.alamat}<div class="text-xs">{kop.alamat}</div>{/if}
					</div>
					{#if kop.logo}<div class="w-14 shrink-0"></div>{/if}
				</div>
				<Isian label="Alamat, telepon, website" panjang bind:nilai={f.address} />
				<div class="col-span-full flex items-end gap-3 text-sm">
					<label class="flex flex-col gap-1">
						<span class="font-medium">Logo (PNG atau JPG, paling besar 1 MB)</span>
						<input type="file" accept="image/png,image/jpeg" onchange={gantiLogo} />
					</label>
					{#if f.logo}
						<Button
							varian="teks"
							onclick={() => {
								if (f) f.logo = '';
							}}>Hapus logo</Button
						>
					{/if}
				</div>
				<details
					class="col-span-full"
					open={Boolean(profil.letterhead_1 || profil.letterhead_2 || profil.publisher)}
				>
					<summary class="cursor-pointer text-sm" style="color:var(--primary)"
						>Ubah tulisan kop (opsional)</summary
					>
					<p class="text-sm mt-2" style="color:var(--muted)">
						Bila dikosongkan, tulisannya disusun dari nama instansi dan daerah.
					</p>
					<div class="grid grid-cols-2 gap-4 mt-3">
						<Isian label="Baris kop 1" bind:nilai={f.letterhead_1} contoh={bawaan.baris1} />
						<Isian label="Baris kop 2" bind:nilai={f.letterhead_2} contoh={bawaan.baris2} />
						<Isian
							label="Penerbit (catatan kaki)"
							bind:nilai={f.publisher}
							contoh={bawaan.penerbit}
						/>
					</div>
				</details>
			</section>

			<div class="flex items-center gap-3">
				<Button varian="utama" type="submit" disabled={proses}
					>{proses ? 'Menyimpan…' : 'Simpan'}</Button
				>
				{#if pesan}<p class="text-sm" style="color:var(--success)" role="status">{pesan}</p>{/if}
				{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
			</div>
		</form>
	{:else if galat}
		<p class="text-sm text-red-700" role="alert">{galat}</p>
	{:else}
		<p class="text-sm" style="color:var(--muted)">Memuat…</p>
	{/if}
</div>
