<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	type Varian = 'utama' | 'kedua' | 'bahaya' | 'teks';
	let {
		varian = 'kedua',
		children,
		...rest
	}: HTMLButtonAttributes & { varian?: Varian; children: Snippet } = $props();
</script>

<button type="button" class="tombol tombol-{varian}" {...rest}>
	{@render children()}
</button>

<style>
	.tombol {
		display: inline-flex;
		align-items: center;
		gap: 0.375rem;
		padding: 0.375rem 0.75rem;
		border-radius: var(--radius);
		font-size: 0.875rem;
		border: 1px solid transparent;
		cursor: pointer;
		white-space: nowrap;
		transition: background-color 0.15s;
	}
	.tombol:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}
	.tombol:focus-visible {
		outline: 2px solid var(--primary);
		outline-offset: 2px;
	}
	.tombol-utama {
		background: var(--primary);
		color: #fff;
	}
	.tombol-utama:hover:not(:disabled) {
		background: var(--primary-hover);
	}
	.tombol-kedua {
		background: var(--surface);
		border-color: var(--border);
		color: var(--text);
	}
	.tombol-kedua:hover:not(:disabled) {
		background: var(--bg);
	}
	.tombol-bahaya {
		background: var(--danger);
		color: #fff;
	}
	.tombol-teks {
		background: none;
		color: var(--primary);
		padding: 0.25rem 0.375rem;
	}
</style>
