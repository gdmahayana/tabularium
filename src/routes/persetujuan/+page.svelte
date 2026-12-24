<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Persetujuan: status pemeriksaan setiap dataset per periode di satu tempat (KF-01..KF-03). -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { api, type Dataset } from '#lib/api';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import StatusPeriode from '#lib/StatusPeriode.svelte';

	let datasets = $state<Dataset[]>([]);
	let galat = $state('');
	let dimuat = $state(false);
	onMount(async () => {
		try {
			datasets = await api.dataset.daftar();
		} catch (e) {
			galat = String(e);
		}
		dimuat = true;
	});
</script>

<div class="p-6 max-w-[1100px] flex flex-col gap-6">
	<div>
		<h1 class="text-xl font-semibold">Persetujuan</h1>
		<p class="text-sm mt-1" style="color:var(--muted)">
			Tandai data yang sudah diperiksa, catat persetujuan Sekretaris DPMD sebagai Walidata
			Pendukung, lalu catat penyerahan ke Walidata. Setiap langkah tercatat di riwayat dan audit.
		</p>
	</div>
	{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
	{#if dimuat && !galat && !datasets.length}
		<EmptyState judul="Belum ada dataset"
			>Buat dataset dulu di <a href="/katalog" class="underline">Katalog Data</a>.</EmptyState
		>
	{/if}
	{#each datasets as d (d.id)}
		<section aria-labelledby="ds-{d.id}">
			<h2 id="ds-{d.id}" class="font-semibold mb-2">
				<a href="/katalog/{d.id}" class="hover:underline">{d.name}</a>
			</h2>
			<StatusPeriode datasetId={d.id} />
		</section>
	{/each}
</div>
