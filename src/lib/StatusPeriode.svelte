<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Status pemeriksaan per periode satu dataset, dengan tombol langkah berikutnya (KF-01..KF-03). -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { api, type DatasetPeriod, type Transisi } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import { langkahDari, type Langkah } from '#lib/status';
	import { daerah } from '#lib/daerah.svelte';
	import { label } from '#lib/labels';
	import { formatWaktu } from '#lib/format';
	import { tautanKualitas } from '#lib/format-kualitas';

	let { datasetId, onberubah }: { datasetId: number; onberubah?: () => void } = $props();

	let periode = $state<DatasetPeriod[]>([]);
	let riwayat = $state<Record<number, Transisi[]>>({});
	let buka = $state<number | null>(null);
	let galat = $state('');

	let dialog: HTMLDialogElement | undefined = $state();
	let aksi = $state<{ p: DatasetPeriod; l: Langkah } | null>(null);
	let f = $state({
		reason: '',
		actor_name: '',
		actor_position: `Sekretaris ${daerah.profil?.singkatan ?? ''}`.trim(),
		decided_at: '',
		evidence_ref: ''
	});
	let fGalat = $state('');
	let proses = $state(false);

	const hariIni = () => new Date().toISOString().slice(0, 10);

	async function muat() {
		try {
			periode = await api.periode.daftar(datasetId);
		} catch (e) {
			galat = String(e);
		}
	}
	onMount(muat);

	async function lihat(p: DatasetPeriod) {
		buka = buka === p.id ? null : p.id;
		if (buka !== null) riwayat[p.id] = await api.periode.riwayat(p.id);
	}

	function mulai(p: DatasetPeriod, l: Langkah) {
		aksi = { p, l };
		f = {
			reason: '',
			actor_name: '',
			actor_position: `Sekretaris ${daerah.profil?.singkatan ?? ''}`.trim(),
			decided_at: hariIni(),
			evidence_ref: ''
		};
		fGalat = '';
		dialog?.showModal();
	}

	async function kirim(e: SubmitEvent) {
		e.preventDefault();
		if (!aksi) return;
		proses = true;
		fGalat = '';
		const perlu = aksi.l.isian;
		try {
			await api.periode.pindah({
				dataset_id: datasetId,
				period_value: aksi.p.period_value,
				to_status: aksi.l.ke,
				reason: f.reason,
				actor_name: perlu.includes('peninjau') ? f.actor_name : null,
				actor_position: perlu.includes('peninjau') ? f.actor_position : null,
				decided_at: perlu.includes('tanggal') ? f.decided_at : null,
				evidence_ref: perlu.includes('bukti') ? f.evidence_ref : null
			});
			dialog?.close();
			const id = aksi.p.id;
			aksi = null;
			await muat();
			if (buka === id) riwayat[id] = await api.periode.riwayat(id);
			onberubah?.();
		} catch (err) {
			fGalat = String(err);
		} finally {
			proses = false;
		}
	}
</script>

{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
{#if periode.length === 0}
	<p class="text-sm" style="color:var(--muted)">
		Belum ada periode berdata. Status muncul setelah data periode itu diimpor atau diisi.
	</p>
{:else}
	<p class="text-sm mb-3" style="color:var(--muted)">
		Alur: Draf → Diperiksa → Disetujui Walidata Pendukung → Diserahkan ke Walidata → Diterima. Hanya
		data yang sudah disetujui yang bisa dipublikasikan. Mulai Diserahkan, data periode itu terkunci.
	</p>
	<div class="rounded-lg border overflow-hidden bg-white" style="border-color:var(--border)">
		<table class="w-full text-sm">
			<thead style="background:var(--bg)">
				<tr>
					<th scope="col" class="text-left px-4 py-2 font-medium">Periode</th>
					<th scope="col" class="text-left px-4 py-2 font-medium">Status</th>
					<th scope="col" class="text-left px-4 py-2 font-medium">Versi</th>
					<th scope="col" class="text-left px-4 py-2 font-medium">Diubah</th>
					<th scope="col" class="text-right px-4 py-2 font-medium">Langkah</th>
				</tr>
			</thead>
			<tbody>
				{#each periode as p (p.id)}
					<tr class="border-t" style="border-color:var(--border)">
						<th scope="row" class="text-left px-4 py-2 font-semibold"
							>{p.period_value || 'Tanpa periode'}</th
						>
						<td class="px-4 py-2">
							<StatusBadge status={p.status} />
							{#if p.locked}<span class="ml-1 text-xs" style="color:var(--muted)">terkunci</span
								>{/if}
						</td>
						<td class="px-4 py-2">{p.version}</td>
						<td class="px-4 py-2" style="color:var(--muted)">{formatWaktu(p.updated_at)}</td>
						<td class="px-4 py-2">
							<div class="flex flex-wrap gap-2 justify-end">
								{#each langkahDari(p.status) as l (l.ke)}
									<Button varian={l.mundur ? 'teks' : 'utama'} onclick={() => mulai(p, l)}
										>{l.label}</Button
									>
								{/each}
								<Button varian="teks" aria-expanded={buka === p.id} onclick={() => lihat(p)}
									>Riwayat</Button
								>
							</div>
						</td>
					</tr>
					{#if buka === p.id}
						<tr>
							<td colspan="5" class="px-4 pb-3" style="background:var(--bg)">
								<ol class="text-sm flex flex-col gap-1 pt-2">
									{#each riwayat[p.id] ?? [] as t (t.id)}
										<li>
											<strong>{label('status_dataset', t.to_status)}</strong>
											· {t.decided_at.slice(0, 10)} · {t.actor_name}{t.actor_position
												? ` (${t.actor_position})`
												: ''} · v{t.version}
											<span style="color:var(--muted)"
												>— {t.reason}{t.evidence_ref ? `; bukti: ${t.evidence_ref}` : ''}</span
											>
										</li>
									{/each}
								</ol>
							</td>
						</tr>
					{/if}
				{/each}
			</tbody>
		</table>
	</div>
{/if}

<dialog
	bind:this={dialog}
	aria-labelledby="judul-dlg-status"
	class="rounded-lg p-0 w-[560px] max-w-[95vw]"
	onclose={() => (aksi = null)}
>
	{#if aksi}
		<form class="flex flex-col" onsubmit={kirim}>
			<div class="px-5 pt-4 pb-3 border-b" style="border-color:var(--border)">
				<h2 id="judul-dlg-status" class="text-base font-semibold">
					{aksi.l.label}: periode {aksi.p.period_value}
				</h2>
				<p class="text-sm mt-1" style="color:var(--muted)">{aksi.l.keterangan}</p>
			</div>
			<div class="px-5 py-4 flex flex-col gap-3 text-sm">
				{#if aksi.l.isian.includes('peninjau')}
					<div class="grid grid-cols-2 gap-3">
						<label class="flex flex-col gap-1"
							><span class="font-medium">Nama peninjau</span>
							<input
								required
								bind:value={f.actor_name}
								class="border rounded px-2 py-1.5"
								style="border-color:var(--border)"
							/></label
						>
						<label class="flex flex-col gap-1"
							><span class="font-medium">Jabatan</span>
							<input
								required
								bind:value={f.actor_position}
								class="border rounded px-2 py-1.5"
								style="border-color:var(--border)"
							/></label
						>
					</div>
				{/if}
				{#if aksi.l.isian.includes('tanggal')}
					<label class="flex flex-col gap-1"
						><span class="font-medium">Tanggal keputusan</span>
						<input
							type="date"
							required
							bind:value={f.decided_at}
							class="border rounded px-2 py-1.5 w-48"
							style="border-color:var(--border)"
						/></label
					>
				{/if}
				{#if aksi.l.isian.includes('bukti')}
					<label class="flex flex-col gap-1"
						><span class="font-medium">Rujukan bukti</span>
						<input
							required
							bind:value={f.evidence_ref}
							placeholder={aksi.l.ke === 'disetujui'
								? 'mis. nomor nota dinas atau disposisi'
								: 'mis. nomor laporan portal atau nama berkas tangkapan layar'}
							class="border rounded px-2 py-1.5"
							style="border-color:var(--border)"
						/></label
					>
				{/if}
				<label class="flex flex-col gap-1"
					><span class="font-medium">Alasan atau catatan</span>
					<textarea
						required
						rows="2"
						bind:value={f.reason}
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"></textarea></label
				>
				{#if fGalat}
					<p class="text-red-700" role="alert">
						{fGalat}
						{#if aksi.l.ke === 'diperiksa'}
							<a
								class="underline"
								href={fGalat.includes('etadata')
									? `/katalog/${datasetId}?tab=metadata`
									: tautanKualitas(datasetId, aksi.p.period_value)}
								>{fGalat.includes('etadata') ? 'Lengkapi metadata' : 'Buka Kualitas Data'}</a
							>
						{:else if aksi.l.ke === 'diserahkan'}
							<a class="underline" href="/paket">Buka Paket serah data</a>
						{/if}
					</p>
				{/if}
			</div>
			<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
				<Button onclick={() => dialog?.close()}>Batal</Button>
				<Button varian={aksi.l.mundur ? 'bahaya' : 'utama'} type="submit" disabled={proses}
					>{proses ? 'Menyimpan…' : aksi.l.label}</Button
				>
			</div>
		</form>
	{/if}
</dialog>
