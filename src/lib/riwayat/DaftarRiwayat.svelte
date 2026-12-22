<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Daftar perubahan per hari. Dipakai menu Riwayat perubahan dan tab di Katalog. -->
<script lang="ts">
	import { api, type Peristiwa, type RincianPeristiwa, type SaringanRiwayat } from '#lib/api';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import Button from '#lib/ui/Button.svelte';
	import { formatJam, perHari, tampilRincian } from '#lib/format-riwayat';

	let {
		saringan,
		disaring = false,
		jumlah = $bindable(0)
	}: { saringan: SaringanRiwayat; disaring?: boolean; jumlah?: number } = $props();

	let daftar = $state<Peristiwa[] | null>(null);
	let masihAda = $state(false);
	let memuat = $state(false);
	let galat = $state('');
	let terbuka = $state<number | null>(null);
	let rincian = $state<RincianPeristiwa | null>(null);
	let urutan = 0; // jawaban saringan lama yang datang terlambat diabaikan

	const kelompok = $derived(perHari(daftar ?? []));
	const satuDataset = $derived(saringan.dataset_id !== null);

	$effect(() => {
		muat({ ...saringan });
	});

	async function muat(s: SaringanRiwayat) {
		const ini = ++urutan;
		galat = '';
		terbuka = null;
		try {
			const h = await api.riwayat.daftar(s);
			if (ini !== urutan) return;
			daftar = h.peristiwa;
			masihAda = h.masih_ada;
			jumlah = h.peristiwa.length;
		} catch (e) {
			if (ini === urutan) galat = String(e);
		}
	}

	async function lanjut() {
		const ini = urutan;
		memuat = true;
		try {
			const h = await api.riwayat.daftar({ ...saringan }, daftar?.at(-1)?.id);
			if (ini !== urutan) return;
			daftar = [...(daftar ?? []), ...h.peristiwa];
			masihAda = h.masih_ada;
			jumlah = daftar.length;
		} catch (e) {
			galat = String(e);
		} finally {
			memuat = false;
		}
	}

	async function buka(p: Peristiwa) {
		if (terbuka === p.id) {
			terbuka = null;
			return;
		}
		terbuka = p.id;
		rincian = null;
		try {
			const r = await api.riwayat.rincian(p);
			if (terbuka === p.id) rincian = r;
		} catch (e) {
			galat = String(e);
		}
	}

	function keterangan(p: Peristiwa): string {
		return [satuDataset ? null : p.objek, p.periode, p.jumlah].filter(Boolean).join(' · ');
	}
</script>

{#if galat}<p class="text-sm text-red-700 mb-3" role="alert">{galat}</p>{/if}
{#if daftar?.length === 0}
	{#if disaring}
		<EmptyState judul="Tidak ada perubahan yang cocok">Ubah saringan atau tanggalnya.</EmptyState>
	{:else}
		<EmptyState judul="Belum ada perubahan">
			Impor, perbaikan nilai, dan perubahan status akan tercatat di sini.
		</EmptyState>
	{/if}
{:else if daftar}
	<div class="flex flex-col gap-5">
		{#each kelompok as k (k.peristiwa[0].id)}
			<section>
				<h2 class="text-xs font-medium mb-1.5" style="color:var(--muted)">{k.hari}</h2>
				<ul class="rounded-lg border bg-white overflow-hidden" style="border-color:var(--border)">
					{#each k.peristiwa as p, i (p.id)}
						<li class={i > 0 ? 'border-t' : ''} style="border-color:var(--border)">
							<button
								type="button"
								class="w-full flex gap-4 px-4 py-2.5 text-left text-sm hover:bg-gray-50"
								aria-expanded={terbuka === p.id}
								onclick={() => buka(p)}
							>
								<span class="shrink-0 w-10 tabular-nums" style="color:var(--muted)"
									>{formatJam(p.waktu)}</span
								>
								<span class="flex-1 min-w-0">
									<span class="font-medium">{p.judul}</span>
									{#if p.dibatalkan}<span style="color:var(--muted)">(kemudian dibatalkan)</span
										>{/if}
									{#if keterangan(p)}
										<span class="block" style="color:var(--muted)">{keterangan(p)}</span>
									{/if}
									{#if p.alasan}<span class="block">“{p.alasan}”</span>{/if}
								</span>
								<span aria-hidden="true" style="color:var(--muted)"
									>{terbuka === p.id ? '▾' : '▸'}</span
								>
							</button>
							{#if terbuka === p.id}
								<div class="pl-18 pr-4 pb-3 text-sm">
									{#if rincian}
										{#if rincian.isi_ditutup}
											<p class="mb-1" style="color:var(--muted)">
												Isinya tidak ditampilkan untuk melindungi data pribadi.
											</p>
										{/if}
										{#if rincian.ada_terhapus}
											<p class="mb-1" style="color:var(--muted)">
												Nilainya sudah dihapus dari dataset, jadi tidak dirinci.
											</p>
										{/if}
										<ul class="max-h-72 overflow-y-auto">
											{#each rincian.baris as b, n (n)}
												<li class="py-0.5 break-words">
													{#if b.objek}<span style="color:var(--muted)">{b.objek}:</span>{/if}
													{tampilRincian(b)}
												</li>
											{/each}
										</ul>
										{#if rincian.sisa > 0}
											<p class="mt-1" style="color:var(--muted)">
												dan {rincian.sisa} catatan lainnya
											</p>
										{/if}
										<p class="mt-1" style="color:var(--muted)">Oleh {p.oleh}</p>
									{:else}
										<p style="color:var(--muted)">Memuat…</p>
									{/if}
								</div>
							{/if}
						</li>
					{/each}
				</ul>
			</section>
		{/each}
	</div>
	{#if masihAda}
		<div class="mt-4">
			<Button onclick={lanjut} disabled={memuat}>
				{memuat ? 'Memuat…' : 'Tampilkan yang lebih lama'}
			</Button>
		</div>
	{/if}
{:else if !galat}
	<p class="text-sm" style="color:var(--muted)">Memuat…</p>
{/if}
