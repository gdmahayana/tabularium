<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Satu isian formulir berlabel: teks, teks panjang, atau pilihan. -->
<script lang="ts">
	let {
		label,
		nilai = $bindable(),
		wajib = false,
		panjang = false,
		pilihan,
		contoh,
		tipe = 'text',
		onselesai
	}: {
		label: string;
		nilai: string | null;
		/** Tanda bintang; kelengkapan diperiksa belakangan, bukan saat menyimpan. */
		wajib?: boolean;
		panjang?: boolean;
		pilihan?: { nilai: string; label: string }[];
		contoh?: string;
		tipe?: 'text' | 'date';
		onselesai?: () => void;
	} = $props();
</script>

<label class="flex flex-col gap-1 text-sm {panjang ? 'col-span-full' : ''}">
	<span class="font-medium"
		>{label}{#if wajib}<span style="color:var(--danger)" title="Wajib untuk metadata lengkap">
				*</span
			>{/if}</span
	>
	{#if pilihan}
		<select bind:value={nilai} class="kotak">
			<option value={null}>Pilih…</option>
			{#each pilihan as p (p.nilai)}<option value={p.nilai}>{p.label}</option>{/each}
		</select>
	{:else if panjang}
		<textarea bind:value={nilai} rows="2" placeholder={contoh} class="kotak"></textarea>
	{:else}
		<input
			type={tipe}
			bind:value={nilai}
			placeholder={contoh}
			class="kotak"
			onchange={() => onselesai?.()}
		/>
	{/if}
</label>

<style>
	.kotak {
		width: 100%;
		border: 1px solid var(--border);
		border-radius: 0.25rem;
		padding: 0.375rem 0.5rem;
		background: #fff;
	}
</style>
