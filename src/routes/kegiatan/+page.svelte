<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Kegiatan statistik (MS-Keg). Satu kegiatan bisa memayungi beberapa dataset. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { api, type Kegiatan } from '#lib/api';
	import ImporIsian from '#lib/ImporIsian.svelte';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import Isian from '#lib/ui/Isian.svelte';
	import { kegiatanBaru, rapikan } from '#lib/format-metadata';
	import { profil } from '#lib/profil.svelte';

	let daftar = $state<Kegiatan[]>([]);
	let cara = $state<{ nilai: string; label: string }[]>([]);
	let memuat = $state(true);
	let galat = $state('');

	let dialog: HTMLDialogElement | undefined = $state();
	let k = $state<Kegiatan | null>(null);
	let fGalat = $state('');
	let proses = $state(false);

	let arsip = $state<Kegiatan | null>(null);
	let dlgArsip = $state(false);

	async function muat() {
		daftar = await api.metadata.kegiatan();
	}

	onMount(async () => {
		try {
			cara = (await api.metadata.pilihan())
				.filter((p) => p.kind === 'cara_pengumpulan')
				.map((p) => ({ nilai: p.code, label: p.name }));
			await muat();
			const minta = daftar.find((x) => x.id === Number(page.url.searchParams.get('id')));
			if (minta) buka(minta);
		} catch (e) {
			galat = String(e);
		} finally {
			memuat = false;
		}
	});

	function buka(x: Kegiatan) {
		k = { ...x };
		fGalat = '';
		dialog?.showModal();
	}

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		if (!k) return;
		proses = true;
		fGalat = '';
		try {
			await api.metadata.simpanKegiatan(rapikan(k));
			dialog?.close();
			await muat();
		} catch (err) {
			fGalat = String(err);
		} finally {
			proses = false;
		}
	}
</script>

<div class="p-6 max-w-[1000px] flex flex-col gap-4">
	<div class="flex items-center justify-between">
		<h1 class="text-xl font-semibold">Kegiatan statistik</h1>
		<div class="flex gap-2">
			<ImporIsian lembar={['Kegiatan']} onselesai={muat} />
			<Button varian="utama" onclick={() => buka(kegiatanBaru(profil))}>Kegiatan baru</Button>
		</div>
	</div>
	{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
	{#if memuat}
		<p class="text-sm" style="color:var(--muted)">Memuat…</p>
	{:else if daftar.length === 0}
		<EmptyState judul="Belum ada kegiatan"
			>Kegiatan menjelaskan cara dataset dikumpulkan. Satu kegiatan bisa dipakai beberapa dataset.</EmptyState
		>
	{:else}
		<div class="rounded-lg border overflow-hidden bg-white" style="border-color:var(--border)">
			<table class="w-full text-sm">
				<thead style="background:var(--bg)">
					<tr>
						<th scope="col" class="text-left px-4 py-2 font-medium">Kegiatan</th>
						<th scope="col" class="text-left px-4 py-2 font-medium">Dataset</th>
						<th scope="col" class="text-left px-4 py-2 font-medium">Metadata</th>
						<th scope="col"><span class="sr-only">Tindakan</span></th>
					</tr>
				</thead>
				<tbody>
					{#each daftar as x (x.id)}
						<tr class="border-t" style="border-color:var(--border)">
							<th scope="row" class="text-left px-4 py-2 font-medium">{x.title}</th>
							<td class="px-4 py-2" style="color:var(--muted)">{x.datasets.join(', ') || '—'}</td>
							<td class="px-4 py-2" title={x.kurang.join(', ')}
								>{x.kurang.length ? `Kurang ${x.kurang.length} isian` : 'Lengkap'}</td
							>
							<td class="px-4 py-2 text-right whitespace-nowrap">
								<Button varian="teks" onclick={() => buka(x)}>Ubah</Button>
								<Button
									varian="teks"
									onclick={() => {
										arsip = x;
										dlgArsip = true;
									}}>Arsipkan</Button
								>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</div>

<dialog
	bind:this={dialog}
	aria-labelledby="judul-dlg-kegiatan"
	class="rounded-lg p-0 w-[720px] max-w-[95vw] m-auto"
	onclose={() => (k = null)}
>
	{#if k}
		<form onsubmit={simpan} class="flex flex-col max-h-[88vh]">
			<h2
				id="judul-dlg-kegiatan"
				class="px-5 py-3 border-b font-semibold"
				style="border-color:var(--border)"
			>
				{k.id === null ? 'Kegiatan baru' : 'Ubah kegiatan'}
			</h2>
			<div class="px-5 py-4 grid grid-cols-2 gap-4 overflow-y-auto">
				<Isian label="Judul kegiatan" wajib panjang bind:nilai={k.title} />
				<Isian label="Penyelenggara" wajib bind:nilai={k.organizer} />
				<Isian
					label="Unit penanggung jawab"
					wajib
					bind:nilai={k.responsible_unit}
					contoh="mis. nama bidang"
				/>
				<Isian label="Tujuan" wajib panjang bind:nilai={k.objective} />
				<Isian label="Cara pengumpulan data" wajib bind:nilai={k.collection_way} pilihan={cara} />
				<Isian
					label="Metode pengumpulan"
					wajib
					bind:nilai={k.collection_method}
					contoh="mis. Pengumpulan data sekunder"
				/>
				<Isian
					label="Sarana pengumpulan"
					wajib
					bind:nilai={k.collection_tool}
					contoh="mis. Unduhan Prodeskel"
				/>
				<Isian label="Unit observasi" wajib bind:nilai={k.observation_unit} contoh="mis. Desa" />
				<Isian label="Jadwal" wajib bind:nilai={k.schedule} contoh="mis. Januari sampai Maret" />
				<Isian label="Frekuensi" wajib bind:nilai={k.frequency} />
				<Isian label="Cakupan wilayah" wajib bind:nilai={k.coverage_area} />
				<Isian
					label="Tahun kegiatan"
					bind:nilai={k.activity_year}
					contoh="Mengikuti periode data"
				/>
				<details class="col-span-full">
					<summary class="cursor-pointer text-sm" style="color:var(--primary)"
						>Rincian lain (opsional)</summary
					>
					<div class="grid grid-cols-2 gap-4 mt-3">
						<Isian label="Penanggung jawab teknis" bind:nilai={k.responsible_person} />
						<Isian label="Alamat penyelenggara" bind:nilai={k.organizer_address} />
						<Isian label="Nomor rekomendasi BPS" bind:nilai={k.recommendation_no} />
						<Isian label="Sektor" bind:nilai={k.sector} />
						<Isian label="Tingkat penyajian" bind:nilai={k.presentation_level} />
						<Isian label="Rencana rilis" bind:nilai={k.release_plan} />
						<Isian label="Latar belakang" panjang bind:nilai={k.background} />
						<Isian label="Pemeriksaan kualitas" panjang bind:nilai={k.quality_control} />
					</div>
				</details>
				{#if fGalat}<p class="col-span-full text-sm text-red-700" role="alert">{fGalat}</p>{/if}
			</div>
			<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
				<Button onclick={() => dialog?.close()}>Batal</Button>
				<Button varian="utama" type="submit" disabled={proses}
					>{proses ? 'Menyimpan…' : 'Simpan'}</Button
				>
			</div>
		</form>
	{/if}
</dialog>

<ConfirmDialog
	bind:terbuka={dlgArsip}
	judul="Arsipkan kegiatan?"
	pesan={`"${arsip?.title ?? ''}" disembunyikan dari daftar. Riwayatnya tetap tersimpan.`}
	labelKonfirmasi="Arsipkan"
	onkonfirmasi={async () => {
		if (arsip?.id != null) await api.metadata.arsipkanKegiatan(arsip.id);
		await muat();
	}}
/>
