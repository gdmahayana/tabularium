<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Deretan tab dengan peran ARIA dan navigasi panah kiri/kanan. -->
<script lang="ts">
	import { tanyaDulu } from '#lib/belum-simpan.svelte';

	let {
		tabs,
		aktif = $bindable(),
		jaga = false,
		onganti
	}: {
		tabs: { nilai: string; label: string }[];
		aktif: string;
		/** Isi tab dibongkar saat pindah: tanya dulu bila ada isian yang belum disimpan. */
		jaga?: boolean;
		onganti?: (nilai: string) => void;
	} = $props();

	function pilih(nilai: string) {
		const ganti = () => {
			aktif = nilai;
			onganti?.(nilai);
		};
		if (jaga && nilai !== aktif) tanyaDulu(ganti);
		else ganti();
	}

	function tombol(e: KeyboardEvent, i: number) {
		if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
		e.preventDefault();
		const n = tabs.length;
		const j = e.key === 'ArrowRight' ? (i + 1) % n : (i - 1 + n) % n;
		const t = tabs.at(j);
		if (!t) return;
		pilih(t.nilai);
		(e.currentTarget as HTMLElement).parentElement
			?.querySelectorAll<HTMLButtonElement>('[role="tab"]')
			.item(j)
			?.focus();
	}
</script>

<div role="tablist" class="flex gap-1 border-b mb-4" style="border-color:var(--border)">
	{#each tabs as t, i (t.nilai)}
		<button
			type="button"
			role="tab"
			aria-selected={aktif === t.nilai}
			tabindex={aktif === t.nilai ? 0 : -1}
			onclick={() => pilih(t.nilai)}
			onkeydown={(e) => tombol(e, i)}
			class="px-4 py-2 text-sm border-b-2 transition-colors -mb-px
             {aktif === t.nilai
				? 'border-blue-600 text-blue-700 font-medium'
				: 'border-transparent text-gray-500 hover:text-gray-700'}"
		>
			{t.label}
		</button>
	{/each}
</div>
