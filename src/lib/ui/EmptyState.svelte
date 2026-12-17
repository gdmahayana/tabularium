<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	let { judul, children }: { judul: string; children?: Snippet } = $props();
</script>

<div
	class="rounded-lg border p-8 text-center"
	style="border-color:var(--border);background:var(--surface)"
>
	<p class="font-medium text-sm">{judul}</p>
	{#if children}
		<div class="text-sm mt-1" style="color:var(--muted)">{@render children()}</div>
	{/if}
</div>
