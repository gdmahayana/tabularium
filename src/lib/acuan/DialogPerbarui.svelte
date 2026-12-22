<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Bandingkan daftar dengan berkas atau rujukan nasional, lalu terapkan perubahan yang dipilih. -->
<script lang="ts">
	import { open } from '@tauri-apps/plugin-dialog';
	import { api, type BedaAcuan, type DaftarAcuan } from '#lib/api';
	import { JUDUL_BEDA, keteranganBeda, pilihanAwal } from '#lib/format-acuan';
	import Button from '#lib/ui/Button.svelte';

	let {
		terbuka = $bindable(false),
		daftar,
		onselesai
	}: {
		terbuka?: boolean;
		daftar: DaftarAcuan;
		onselesai: (n: number) => void | Promise<void>;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let berkas = $state<string | null>(null);
	let beda = $state<BedaAcuan[] | null>(null);
	let pilihan = $state<string[]>([]);
	let alasan = $state('');
	let proses = $state(false);
	let galat = $state('');

	const JENIS = ['ubah', 'baru', 'aktif', 'hilang'] as const;
	const wilayah = $derived(daftar.kind === 'wilayah');

	$effect(() => {
		if (!dialog) return;
		if (terbuka && !dialog.open) {
			beda = null;
			galat = '';
			alasan = '';
			dialog.showModal();
		} else if (!terbuka && dialog.open) dialog.close();
	});

	async function banding(path: string | null) {
		proses = true;
		galat = '';
		try {
			beda = await api.acuan.banding(daftar.id, path);
			berkas = path;
			pilihan = pilihanAwal(beda);
		} catch (e) {
			galat = String(e);
		} finally {
			proses = false;
		}
	}

	async function dariBerkas() {
		const path = await open({ filters: [{ name: 'Excel atau CSV', extensions: ['xlsx', 'csv'] }] });
		if (typeof path === 'string') await banding(path);
	}

	async function terapkan() {
		proses = true;
		galat = '';
		try {
			const n = await api.acuan.terapkan(daftar.id, berkas, pilihan, alasan);
			terbuka = false;
			await onselesai(n);
		} catch (e) {
			galat = String(e);
		} finally {
			proses = false;
		}
	}
</script>

<dialog
	bind:this={dialog}
	onclose={() => (terbuka = false)}
	aria-labelledby="judul-perbarui"
	class="rounded-lg p-0 w-[640px] max-w-[95vw] m-auto"
>
	<div class="flex flex-col max-h-[85vh] text-sm">
		<h2 id="judul-perbarui" class="text-base font-semibold px-5 pt-4 pb-3">
			Perbarui daftar {daftar.name}
		</h2>
		<div class="px-5 pb-4 overflow-y-auto flex flex-col gap-4">
			{#if beda === null}
				<p style="color:var(--muted)">
					Berkas berisi kolom Nama, dan boleh Kode{daftar.link_list_id
						? ' serta Terhubung ke'
						: ''}. Perbedaannya ditampilkan dulu; belum ada yang berubah sampai Anda menerapkannya.
				</p>
				<div class="flex flex-wrap gap-2">
					<Button onclick={dariBerkas} disabled={proses}>Pilih berkas Excel atau CSV</Button>
					{#if wilayah}
						<Button onclick={() => banding(null)} disabled={proses}>Pakai rujukan nasional</Button>
					{/if}
				</div>
			{:else if beda.length === 0}
				<p>Tidak ada perbedaan. Daftar sudah sama dengan pembandingnya.</p>
			{:else}
				{#each JENIS as j (j)}
					{@const isi = beda.filter((b) => b.jenis === j)}
					{#if isi.length > 0}
						<fieldset>
							<legend class="font-medium mb-1">{JUDUL_BEDA[j]} ({isi.length})</legend>
							{#if j === 'hilang'}
								<p class="mb-1" style="color:var(--muted)">
									Centang hanya bila memang tidak berlaku lagi. Data lamanya tetap tersimpan.
								</p>
							{/if}
							{#each isi as b (b.kunci)}
								<label class="flex items-start gap-2 py-0.5">
									<input type="checkbox" bind:group={pilihan} value={b.kunci} class="mt-1" />
									<span
										>{b.level === 'kecamatan' ? 'Kecamatan ' : ''}{keteranganBeda(
											b,
											wilayah
										)}{#if b.punya_data}<span style="color:var(--muted)">, sudah punya data</span
											>{/if}</span
									>
								</label>
							{/each}
						</fieldset>
					{/if}
				{/each}
				<label class="flex flex-col gap-1">
					<span class="font-medium">Alasan</span>
					<input
						bind:value={alasan}
						placeholder="mis. Perubahan susunan perangkat daerah"
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"
					/>
				</label>
			{/if}
			{#if galat}<p role="alert" style="color:var(--danger)">{galat}</p>{/if}
		</div>
		<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
			<Button onclick={() => (terbuka = false)} disabled={proses}>Tutup</Button>
			{#if beda && beda.length > 0}
				<Button
					varian="utama"
					onclick={terapkan}
					disabled={proses || pilihan.length === 0 || !alasan.trim()}
				>
					Terapkan {pilihan.length} perubahan
				</Button>
			{/if}
		</div>
	</div>
</dialog>
