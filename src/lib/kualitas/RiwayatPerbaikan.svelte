<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { api, type Perbaikan } from '#lib/api';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import { label } from '#lib/labels';
	import { formatWaktu } from '#lib/format';
	import { tampilNilai } from '#lib/format-kualitas';

	let { datasetId, periode }: { datasetId: number; periode: string } = $props();
	let daftar = $state<Perbaikan[] | null>(null);
	let galat = $state('');
	onMount(async () => {
		try {
			daftar = await api.perbaikan.riwayat(datasetId, periode);
		} catch (e) {
			galat = String(e);
		}
	});
</script>

{#if galat}
	<p class="text-sm text-red-700" role="alert">{galat}</p>
{:else if daftar?.length === 0}
	<EmptyState judul="Belum ada perbaikan">
		Setiap nilai yang diperbaiki akan tercatat di sini beserta alasan dan nilai lamanya.
	</EmptyState>
{:else if daftar}
	<ol class="flex flex-col gap-3 text-sm">
		{#each daftar as p (p.id)}
			<li class="rounded-lg border bg-white px-4 py-3" style="border-color:var(--border)">
				<p class="font-medium">{p.reason}</p>
				<p style="color:var(--muted)">
					{formatWaktu(p.corrected_at)} · versi {p.data_version}{p.from_status !== 'draf'
						? ` · status sebelumnya ${label('status_dataset', p.from_status)}`
						: ''}{p.evidence_ref ? ` · bukti: ${p.evidence_ref}` : ''}
				</p>
				<ul class="mt-2 max-h-60 overflow-y-auto">
					{#each p.items as i, n (n)}
						<li class="py-0.5">
							{i.unit_name}, {i.variable_name}:
							<span style="color:var(--muted)">{tampilNilai(i.old_status, i.old_value)}</span>
							menjadi <strong class="font-medium">{tampilNilai(i.new_status, i.new_value)}</strong>
						</li>
					{/each}
				</ul>
			</li>
		{/each}
	</ol>
{/if}
