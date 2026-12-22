<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';
	import { MENU_UTAMA, MENU_BAWAH, menuAktif, type ItemMenu } from '#lib/navigasi';
	import { onMount } from 'svelte';
	import { daerah, muatDaerah } from '#lib/daerah.svelte';
	import PilihDaerah from '#lib/wilayah/PilihDaerah.svelte';
	let { children } = $props();

	onMount(muatDaerah);
</script>

{#snippet item(m: ItemMenu)}
	{#if m.href}
		<a
			href={m.href}
			aria-current={menuAktif(m.href, page.url.pathname) ? 'page' : undefined}
			class="flex items-center px-3 py-1.5 rounded-md mx-2 my-0.5 text-sm transition-colors
             {menuAktif(m.href, page.url.pathname)
				? 'bg-blue-50 text-blue-700 font-medium'
				: 'text-gray-700 hover:bg-gray-100'}"
		>
			{m.label}
		</a>
	{:else}
		<span
			class="flex items-center justify-between px-3 py-1.5 mx-2 my-0.5 text-sm cursor-default"
			style="color:var(--muted);opacity:0.7"
			title="Belum tersedia, direncanakan di {m.tahap}"
		>
			{m.label}
			<span class="text-[10px] uppercase tracking-wide">{m.tahap}</span>
		</span>
	{/if}
{/snippet}

{#if daerah.galat}
	<p class="p-6 text-sm" role="alert" style="color:var(--danger)">
		Data daerah tidak dapat dibaca. Tutup lalu buka kembali aplikasi. {daerah.galat}
	</p>
{:else if !daerah.siap}
	<p class="p-6 text-sm" style="color:var(--muted)">Memuat…</p>
{:else if !daerah.profil}
	<main class="min-h-screen flex items-start justify-center p-6 pt-16">
		<div
			class="w-full max-w-lg rounded-lg border p-6"
			style="background:var(--surface);border-color:var(--border)"
		>
			<h1 class="text-xl font-semibold">Pilih daerah Anda</h1>
			<p class="text-sm mt-1 mb-5" style="color:var(--muted)">
				Kecamatan, desa, dan kelurahannya diisi otomatis. Daerah bisa diganti selama belum ada data.
			</p>
			<PilihDaerah onselesai={muatDaerah} />
		</div>
	</main>
{:else}
	<div class="flex h-screen overflow-hidden">
		<aside class="w-56 shrink-0 border-r flex flex-col bg-white" style="border-color:var(--border)">
			<div class="px-4 py-4 border-b" style="border-color:var(--border)">
				<div class="font-bold text-sm tracking-tight">TABULARIUM</div>
				<div class="text-xs mt-0.5" style="color:var(--muted)">
					Statistik Sektoral {daerah.profil?.singkatan ?? ''}
				</div>
			</div>
			<nav class="flex-1 py-2 overflow-y-auto" aria-label="Menu utama">
				{#each MENU_UTAMA as kelompok}
					{#if kelompok.judul}
						<div
							class="px-5 pt-4 pb-1 text-[11px] font-semibold uppercase tracking-wide"
							style="color:var(--muted)"
						>
							{kelompok.judul}
						</div>
					{/if}
					{#each kelompok.item as m}
						{@render item(m)}
					{/each}
				{/each}
			</nav>
			<nav class="py-2 border-t" style="border-color:var(--border)" aria-label="Menu lain">
				{#each MENU_BAWAH as m}
					{@render item(m)}
				{/each}
			</nav>
			<div class="px-4 py-2 border-t text-xs" style="border-color:var(--border);color:var(--muted)">
				Versi 0.1.0
			</div>
		</aside>

		<main class="flex-1 overflow-y-auto">
			{@render children()}
		</main>
	</div>
{/if}
