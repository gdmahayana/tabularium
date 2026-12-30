<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';
	import { MENU_UTAMA, MENU_BAWAH, menuAktif, type ItemMenu } from '#lib/navigasi';
	import { beforeNavigate, goto } from '$app/navigation';
	import { adaBelumSimpan, tunda } from '#lib/belum-simpan.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
	import { onMount } from 'svelte';
	import logo from '#lib/assets/logo.svg';
	import { judulStatistik } from '#lib/format-profil';
	import { muatProfil, profil } from '#lib/profil.svelte';
	let { children } = $props();

	// Bila gagal, halaman Profil instansi yang menampilkan galatnya.
	onMount(() => void muatProfil().catch(() => {}));

	// Isian yang belum disimpan hilang bila halamannya ditinggalkan, jadi tanya dulu.
	let diizinkan = false;
	beforeNavigate((nav) => {
		const tujuan = nav.to?.url;
		if (diizinkan || nav.willUnload || !tujuan || !adaBelumSimpan()) return;
		nav.cancel();
		tunda.aksi = async () => {
			diizinkan = true;
			try {
				await goto(tujuan);
			} finally {
				diizinkan = false;
			}
		};
	});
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

<div class="flex h-screen overflow-hidden">
	<aside class="w-56 shrink-0 border-r flex flex-col bg-white" style="border-color:var(--border)">
		<div class="px-4 py-4 border-b" style="border-color:var(--border)">
			<div class="flex items-center gap-2.5">
				<img src={logo} alt="" width="36" height="36" class="shrink-0" />
				<div class="min-w-0">
					<div class="font-bold text-sm tracking-tight">Tabularium</div>
					<div class="text-xs mt-0.5" style="color:var(--muted)">{judulStatistik(profil)}</div>
				</div>
			</div>
			{#if profil.termuat && !profil.is_saved}
				<a
					href="/profil-instansi"
					class="text-xs underline mt-1 inline-block"
					style="color:var(--primary)">Isi Profil instansi</a
				>
			{/if}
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

<ConfirmDialog
	bind:terbuka={
		() => tunda.aksi !== null,
		(v) => {
			if (!v) tunda.aksi = null;
		}
	}
	judul="Buang isian yang belum disimpan?"
	pesan="Isian di halaman ini belum disimpan dan akan hilang. Pilih Batal untuk kembali dan menyimpannya."
	labelKonfirmasi="Buang dan lanjutkan"
	bahaya
	onkonfirmasi={async () => {
		await tunda.aksi?.();
	}}
/>
