<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Paket serah data: satu baris per dataset-periode yang sudah disetujui
     (docs/spec/paket-serah-data.md). -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { open } from '@tauri-apps/plugin-dialog';
	import { api, type HasilPaket, type PeriodePaket } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import { formatWaktu } from '#lib/format';

	let daftar = $state<PeriodePaket[]>([]);
	let memuat = $state(true);
	let galat = $state('');
	let proses = $state<number | null>(null);
	let hasil = $state<{ untuk: string; isi: HasilPaket } | null>(null);

	/** Yang dibuka adalah folder yang memuat berkas ini, jadi tunjuk satu berkas di dalam paket. */
	async function bukaFolder(folder: string) {
		galat = '';
		try {
			await api.bukaFolder(`${folder}/manifest.json`);
		} catch (e) {
			galat = String(e);
		}
	}

	let kecil = $state<PeriodePaket | null>(null);
	let dlgKecil = $state(false);

	onMount(async () => {
		try {
			daftar = await api.paket.daftar();
		} catch (e) {
			galat = String(e);
		} finally {
			memuat = false;
		}
	});

	async function buat(p: PeriodePaket) {
		galat = '';
		hasil = null;
		try {
			const folder = await open({ directory: true, title: 'Pilih folder untuk paket' });
			if (typeof folder !== 'string') return;
			proses = p.periode.id;
			const isi = await api.paket.buat(p.periode.dataset_id, p.periode.period_value, folder);
			hasil = { untuk: `${p.dataset_name} ${p.periode.period_value}`, isi };
			daftar = await api.paket.daftar();
		} catch (e) {
			galat = String(e);
		} finally {
			proses = null;
		}
	}
</script>

<div class="p-6 max-w-[1000px] flex flex-col gap-4">
	<div>
		<h1 class="text-xl font-semibold">Paket serah data</h1>
		<p class="text-sm mt-1" style="color:var(--muted)">
			Berisi data, metadata, laporan pemeriksaan, dan lembar yang siap diketik ke portal Satu Data.
		</p>
	</div>
	{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
	{#if hasil}
		<div
			class="rounded-lg border p-4 text-sm"
			style="border-color:#86efac;background:#f0fdf4"
			role="status"
		>
			<p class="font-medium">Paket {hasil.untuk} selesai dibuat.</p>
			<p class="mt-1 break-all">{hasil.isi.folder}</p>
			<p class="mt-1" style="color:var(--muted)">
				{hasil.isi.berkas.map((b) => b.nama).join(', ')}, manifest.json
			</p>
			<div class="mt-3">
				<Button onclick={() => hasil && bukaFolder(hasil.isi.folder)}>Buka folder</Button>
			</div>
		</div>
	{/if}
	{#if memuat}
		<p class="text-sm" style="color:var(--muted)">Memuat…</p>
	{:else if daftar.length === 0}
		<EmptyState judul="Belum ada data yang disetujui"
			>Paket bisa dibuat setelah persetujuan dicatat di menu <a
				class="underline"
				href="/persetujuan">Persetujuan</a
			>.</EmptyState
		>
	{:else}
		<div class="rounded-lg border overflow-hidden bg-white" style="border-color:var(--border)">
			<table class="w-full text-sm">
				<thead style="background:var(--bg)">
					<tr>
						<th scope="col" class="text-left px-4 py-2 font-medium">Dataset</th>
						<th scope="col" class="text-left px-4 py-2 font-medium">Periode</th>
						<th scope="col" class="text-left px-4 py-2 font-medium">Status</th>
						<th scope="col" class="text-left px-4 py-2 font-medium">Paket</th>
						<th scope="col"><span class="sr-only">Tindakan</span></th>
					</tr>
				</thead>
				<tbody>
					{#each daftar as p (p.periode.id)}
						<tr class="border-t" style="border-color:var(--border)">
							<th scope="row" class="text-left px-4 py-2 font-medium">{p.dataset_name}</th>
							<td class="px-4 py-2">{p.periode.period_value || 'Tanpa periode'}</td>
							<td class="px-4 py-2"><StatusBadge status={p.periode.status} /></td>
							<td class="px-4 py-2" title={p.paket?.folder}>
								{#if p.paket}
									{formatWaktu(p.paket.created_at)}
								{:else if p.metadata_kurang}
									<a class="underline" href="/katalog/{p.periode.dataset_id}?tab=metadata"
										>Lengkapi metadata dulu</a
									>
								{:else}
									<span style="color:var(--muted)">Belum dibuat</span>
								{/if}
							</td>
							<td class="px-4 py-2 text-right whitespace-nowrap">
								{#if p.paket}
									{@const folder = p.paket.folder}
									<Button varian="teks" onclick={() => bukaFolder(folder)}>Buka folder</Button>
								{/if}
								<Button
									varian={p.paket ? 'teks' : 'utama'}
									disabled={proses !== null || p.metadata_kurang > 0}
									onclick={() => {
										if (p.rekap_kecil.length) {
											kecil = p;
											dlgKecil = true;
										} else buat(p);
									}}
									>{proses === p.periode.id
										? 'Membuat…'
										: p.paket
											? 'Buat lagi'
											: 'Buat paket'}</Button
								>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</div>
<ConfirmDialog
	bind:terbuka={dlgKecil}
	judul="Ada kelompok yang isinya kurang dari 5 orang"
	pesan={`Orangnya bisa ditebak dari rekap ini:\n${(kecil?.rekap_kecil ?? []).join('\n')}\n\nPastikan penerimanya memang berhak, atau gabungkan kelompoknya dulu.`}
	labelKonfirmasi="Tetap buat paket"
	onkonfirmasi={() => {
		if (kecil) buat(kecil);
	}}
/>
