<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Tab Metadata satu dataset: penandaan UU 28/2026, sumber, kegiatan, dan yang masih kurang. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import {
		api,
		type JenisPilihan,
		type Kegiatan,
		type KelengkapanMetadata,
		type MetadataDataset,
		type PilihanMetadata
	} from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import Isian from '#lib/ui/Isian.svelte';
	import { jagaIsian } from '#lib/belum-simpan.svelte';
	import { rapikan, tautanKekurangan, usulanProdusen } from '#lib/format-metadata';
	import { muatProfil, profil } from '#lib/profil.svelte';

	let { datasetId, onberubah }: { datasetId: number; onberubah?: () => void } = $props();

	let m = $state<MetadataDataset | null>(null);
	let kegiatan = $state<Kegiatan[]>([]);
	let pilihan = $state<PilihanMetadata[]>([]);
	let lengkap = $state<KelengkapanMetadata | null>(null);
	let galat = $state('');
	let pesan = $state('');
	let proses = $state(false);

	/** Isi terakhir yang tersimpan, untuk tahu ada yang belum disimpan. */
	let tersimpan = '';
	const sidik = () => (m ? JSON.stringify(rapikan(m)) : '');
	jagaIsian(() => m !== null && sidik() !== tersimpan);

	const opsi = (kind: JenisPilihan) =>
		pilihan.filter((p) => p.kind === kind).map((p) => ({ nilai: p.code, label: p.name }));
	const kurangLain = $derived(lengkap?.kekurangan.filter((k) => k.bagian !== 'dataset') ?? []);
	const kurangIni = $derived(lengkap?.kekurangan.find((k) => k.bagian === 'dataset'));

	onMount(async () => {
		try {
			[m, kegiatan, pilihan, lengkap] = await Promise.all([
				api.metadata.dataset(datasetId),
				api.metadata.kegiatan(),
				api.metadata.pilihan(),
				api.metadata.kelengkapan(datasetId)
			]);
			await muatProfil();
			usulkan();
			tersimpan = sidik();
		} catch (e) {
			galat = String(e);
		}
	});

	/** Isi produsen dan pengompilasi hanya bila masih kosong; pengguna tetap yang menyimpan. */
	function usulkan() {
		if (!m) return;
		const u = usulanProdusen(m.source, profil);
		if (!u) return;
		m.primary_producer ||= u.primary_producer;
		m.compiler ||= u.compiler;
	}

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		if (!m) return;
		proses = true;
		galat = '';
		pesan = '';
		try {
			const dikirim = sidik();
			await api.metadata.simpanDataset(rapikan(m));
			tersimpan = dikirim;
			lengkap = await api.metadata.kelengkapan(datasetId);
			pesan = 'Tersimpan.';
			onberubah?.();
		} catch (err) {
			galat = String(err);
		} finally {
			proses = false;
		}
	}
</script>

{#if m && lengkap}
	<div class="max-w-[760px] flex flex-col gap-6">
		<div class="text-sm" role="status">
			{#if lengkap.lengkap}
				<p style="color:#166534">Metadata lengkap.</p>
			{:else}
				<p>
					Metadata belum lengkap.
					{#if kurangIni}Di halaman ini masih kurang {kurangIni.isian.join(', ')}.{/if}
				</p>
				{#if kurangLain.length}
					<details class="mt-1" open={!kurangIni}>
						<summary class="cursor-pointer" style="color:var(--primary)"
							>{kurangLain.length} bagian lain perlu dilengkapi</summary
						>
						<ul class="mt-2 flex flex-col gap-1">
							{#each kurangLain as k (`${k.bagian}${k.id}`)}
								<li>
									<a class="underline" href={tautanKekurangan(k, datasetId)}>{k.nama}</a>
									<span style="color:var(--muted)">({k.bagian}): {k.isian.join(', ')}</span>
								</li>
							{/each}
						</ul>
					</details>
				{/if}
			{/if}
			{#if lengkap.saran.length}
				<details class="mt-1">
					<summary class="cursor-pointer" style="color:var(--muted)"
						>{lengkap.saran.length} saran nama indikator</summary
					>
					<ul class="mt-2 list-disc pl-5" style="color:var(--muted)">
						{#each lengkap.saran as s (s)}<li>{s}</li>{/each}
					</ul>
				</details>
			{/if}
		</div>

		<form class="flex flex-col gap-6" onsubmit={simpan}>
			<section class="grid sm:grid-cols-3 gap-4" aria-labelledby="md-penandaan">
				<h2 id="md-penandaan" class="col-span-full font-semibold -mb-2">Penandaan data</h2>
				<Isian label="Klaster" wajib bind:nilai={m.cluster} pilihan={opsi('klaster')} />
				<Isian
					label="Klasifikasi"
					wajib
					bind:nilai={m.access_class}
					pilihan={opsi('klasifikasi')}
				/>
				<Isian label="Jenis data" wajib bind:nilai={m.data_kind} pilihan={opsi('jenis_data')} />
				{#if m.access_class === 'terbatas' || m.access_class === 'tertutup'}
					<p class="col-span-full text-sm -mt-2" style="color:var(--muted)">
						Data ini tidak akan masuk ke lembar input portal dan publikasi.
					</p>
				{/if}
			</section>

			<section class="grid sm:grid-cols-2 gap-4" aria-labelledby="md-sumber">
				<h2 id="md-sumber" class="col-span-full font-semibold -mb-2">Sumber dan jadwal</h2>
				<Isian
					label="Sumber"
					wajib
					bind:nilai={m.source}
					contoh="mis. Prodeskel"
					onselesai={usulkan}
				/>
				<Isian
					label="Produsen data"
					wajib
					bind:nilai={m.primary_producer}
					contoh="mis. Pemerintah desa"
				/>
				<Isian label="Pengompilasi" bind:nilai={m.compiler} />
				<Isian
					label="Waktu pengumpulan"
					wajib
					bind:nilai={m.collection_time}
					contoh="mis. Januari sampai Maret"
				/>
				<Isian
					label="Jadwal pemutakhiran"
					wajib
					bind:nilai={m.update_schedule}
					contoh="mis. Tahunan"
				/>
				<label class="flex flex-col gap-1 text-sm">
					<span class="font-medium"
						>Kegiatan statistik<span style="color:var(--danger)"> *</span></span
					>
					<select
						bind:value={m.activity_id}
						class="border rounded px-2 py-1.5 bg-white w-full"
						style="border-color:var(--border)"
					>
						<option value={null}>Pilih…</option>
						{#each kegiatan as k (k.id)}<option value={k.id}>{k.title}</option>{/each}
					</select>
					{#if kegiatan.length === 0}
						<a class="underline" href="/kegiatan">Buat kegiatan dulu</a>
					{/if}
				</label>
			</section>

			<details open={!!m.data_list_year}>
				<summary class="cursor-pointer font-semibold">Daftar Data Forum SDD (opsional)</summary>
				<div class="grid sm:grid-cols-3 gap-4 mt-3">
					<Isian label="Tahun Daftar Data" bind:nilai={m.data_list_year} contoh="mis. 2027" />
					<Isian label="Nomor berita acara" bind:nilai={m.data_list_ba_number} />
					<Isian label="Tanggal berita acara" tipe="date" bind:nilai={m.data_list_ba_date} />
				</div>
			</details>

			<div class="flex items-center gap-3">
				<Button varian="utama" type="submit" disabled={proses}
					>{proses ? 'Menyimpan…' : 'Simpan'}</Button
				>
				{#if pesan}<span class="text-sm" style="color:#166534" role="status">{pesan}</span>{/if}
				{#if galat}<span class="text-sm text-red-700" role="alert">{galat}</span>{/if}
			</div>
		</form>
	</div>
{:else if galat}
	<p class="text-sm text-red-700" role="alert">{galat}</p>
{:else}
	<p class="text-sm" style="color:var(--muted)">Memuat…</p>
{/if}
