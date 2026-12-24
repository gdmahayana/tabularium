<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Daftar yang diarsipkan, terlipat, dengan tombol Pulihkan (docs/spec/arsip.md). -->
<script lang="ts">
	import type { ItemArsip } from '#lib/api';
	import { formatWaktu } from '#lib/format';
	import Button from '#lib/ui/Button.svelte';

	let {
		judul,
		daftar,
		onpulihkan
	}: {
		judul: string;
		daftar: ItemArsip[];
		onpulihkan: (item: ItemArsip) => Promise<void>;
	} = $props();

	let proses = $state<number | null>(null);
	let galat = $state('');

	async function pulihkan(item: ItemArsip) {
		proses = item.id;
		galat = '';
		try {
			await onpulihkan(item);
		} catch (e) {
			galat = String(e);
		} finally {
			proses = null;
		}
	}
</script>

{#if daftar.length || galat}
	<details class="mt-4 text-sm">
		<summary class="cursor-pointer" style="color:var(--muted)">{judul} ({daftar.length})</summary>
		{#if galat}<p class="mt-2" style="color:var(--danger)" role="alert">{galat}</p>{/if}
		<ul class="mt-2 rounded-lg border bg-white" style="border-color:var(--border)">
			{#each daftar as item (item.id)}
				<li
					class="flex items-center justify-between gap-3 px-3 py-2 border-t first:border-t-0"
					style="border-color:var(--border)"
				>
					<span class="min-w-0">
						{item.name}
						<span class="block text-xs" style="color:var(--muted)"
							>Diarsipkan {formatWaktu(item.archived_at)}</span
						>
					</span>
					<Button
						onclick={() => pulihkan(item)}
						disabled={proses !== null}
						aria-label="Pulihkan {item.name}"
						>{proses === item.id ? 'Memulihkan…' : 'Pulihkan'}</Button
					>
				</li>
			{/each}
		</ul>
	</details>
{/if}
