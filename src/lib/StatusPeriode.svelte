<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Status pemeriksaan per periode, syarat langkah berikutnya, dan tombolnya (KF-01..KF-03).
     Tanpa `datasetId`, semua dataset tampil dalam satu tabel. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { api, type DatasetPeriod, type SyaratPeriode, type Transisi } from '#lib/api';
	import DialogStatus from '#lib/DialogStatus.svelte';
	import Button from '#lib/ui/Button.svelte';
	import StatusBadge from '#lib/ui/StatusBadge.svelte';
	import { langkahDari, type Langkah } from '#lib/status';
	import { syaratPeriode } from '#lib/langkah-kerja';
	import { label } from '#lib/labels';
	import { formatWaktu } from '#lib/format';

	let { datasetId = null, onberubah }: { datasetId?: number | null; onberubah?: () => void } =
		$props();

	let daftar = $state<SyaratPeriode[]>([]);
	let riwayat = $state<Record<number, Transisi[]>>({});
	let buka = $state<number | null>(null);
	let galat = $state('');
	let dimuat = $state(false);
	let aksi = $state<{ p: DatasetPeriod; l: Langkah } | null>(null);

	const semua = $derived(datasetId === null);
	const namaAksi = $derived(
		(semua && daftar.find((s) => s.periode.id === aksi?.p.id)?.dataset_name) || ''
	);

	async function muat() {
		galat = '';
		try {
			daftar = await api.periode.syarat(datasetId);
		} catch (e) {
			galat = String(e);
		} finally {
			dimuat = true;
		}
	}
	onMount(muat);

	async function lihat(p: DatasetPeriod) {
		buka = buka === p.id ? null : p.id;
		if (buka !== null) riwayat[p.id] = await api.periode.riwayat(p.id);
	}

	async function selesai(p: DatasetPeriod) {
		await muat();
		if (buka === p.id) riwayat[p.id] = await api.periode.riwayat(p.id);
		onberubah?.();
	}
</script>

{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
{#if !dimuat}
	<p class="text-sm" style="color:var(--muted)">Memuat…</p>
{:else if daftar.length === 0}
	{#if !galat}
		<p class="text-sm" style="color:var(--muted)">
			Belum ada periode berdata. Status muncul setelah data periode itu diimpor atau diisi.
		</p>
	{/if}
{:else}
	<p class="text-sm mb-3 max-w-[820px]" style="color:var(--muted)">
		Alur: Draf, Diperiksa, Disetujui Walidata Pendukung, Diserahkan ke Walidata, lalu Diterima.
		Hanya data yang sudah disetujui yang bisa dipublikasikan. Mulai Diserahkan, data periode itu
		terkunci.
	</p>
	<div class="rounded-lg border overflow-x-auto bg-white" style="border-color:var(--border)">
		<table class="w-full text-sm">
			<thead style="background:var(--bg)">
				<tr>
					{#if semua}<th scope="col" class="text-left px-4 py-2 font-medium">Dataset</th>{/if}
					<th scope="col" class="text-left px-4 py-2 font-medium">Periode</th>
					<th scope="col" class="text-left px-4 py-2 font-medium">Status</th>
					<th scope="col" class="text-left px-4 py-2 font-medium">Syarat langkah berikutnya</th>
					<th scope="col" class="text-right px-4 py-2 font-medium">Langkah</th>
				</tr>
			</thead>
			<tbody>
				{#each daftar as s (s.periode.id)}
					{@const p = s.periode}
					{@const syarat = syaratPeriode(s)}
					{@const siap = syarat.every((x) => x.terpenuhi)}
					<tr class="border-t align-top" style="border-color:var(--border)">
						{#if semua}
							<th scope="row" class="text-left px-4 py-3 font-semibold">
								<a
									href={resolve('/katalog/[id]', { id: String(p.dataset_id) })}
									class="hover:underline">{s.dataset_name}</a
								>
							</th>
						{/if}
						<svelte:element
							this={semua ? 'td' : 'th'}
							scope={semua ? undefined : 'row'}
							class="text-left px-4 py-3 {semua ? '' : 'font-semibold'}"
							>{p.period_value || 'Tanpa periode'}</svelte:element
						>
						<td class="px-4 py-3">
							<StatusBadge status={p.status} />
							{#if p.locked}<span class="ml-1 text-xs" style="color:var(--muted)">terkunci</span
								>{/if}
							<span class="block text-xs mt-1 whitespace-nowrap" style="color:var(--muted)"
								>{p.version > 1 ? `Versi ${p.version}, ` : ''}{formatWaktu(p.updated_at)}</span
							>
						</td>
						<td class="px-4 py-3">
							{#if p.status === 'diterima'}
								<span style="color:var(--muted)">Selesai</span>
							{:else if siap}
								<span style="color:#166534">✓ Semua syarat terpenuhi</span>
							{:else}
								<ul class="flex flex-col gap-1">
									{#each syarat as x (x.judul)}
										<li class="flex gap-2">
											<span aria-hidden="true" style="color:{x.terpenuhi ? '#166534' : '#b45309'}"
												>{x.terpenuhi ? '✓' : '○'}</span
											>
											<span>
												{x.teks}{#if !x.terpenuhi}.
													<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
													<a
														href={x.href}
														class="underline whitespace-nowrap"
														style="color:var(--primary)">{x.tombol}</a
													>{/if}
											</span>
										</li>
									{/each}
								</ul>
							{/if}
						</td>
						<td class="px-4 py-3">
							<div class="flex flex-wrap gap-2 justify-end">
								{#each langkahDari(p.status) as l (l.ke)}
									<Button
										varian={l.mundur ? 'teks' : siap ? 'utama' : 'kedua'}
										disabled={!l.mundur && !siap}
										title={!l.mundur && !siap ? 'Penuhi dulu syarat di sebelah kiri' : undefined}
										onclick={() => (aksi = { p, l })}>{l.label}</Button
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
							<td colspan={semua ? 5 : 4} class="px-4 pb-3" style="background:var(--bg)">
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

<DialogStatus bind:aksi nama={namaAksi} onselesai={selesai} />
