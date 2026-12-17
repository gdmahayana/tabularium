<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!--
  Dialog konfirmasi pengganti confirm()/alert() bawaan peramban.
  Bila `mintaAlasan` aktif, tombol konfirmasi baru bisa ditekan setelah alasan diisi;
  alasan dikirim ke `onkonfirmasi` agar bisa dicatat di audit.
-->
<script lang="ts">
	import Button from './Button.svelte';

	let {
		terbuka = $bindable(false),
		judul,
		pesan,
		labelKonfirmasi = 'Lanjutkan',
		bahaya = false,
		mintaAlasan = false,
		onkonfirmasi
	}: {
		terbuka?: boolean;
		judul: string;
		pesan: string;
		labelKonfirmasi?: string;
		bahaya?: boolean;
		mintaAlasan?: boolean;
		onkonfirmasi: (alasan: string) => void | Promise<void>;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let alasan = $state('');
	let proses = $state(false);
	let galat = $state('');

	$effect(() => {
		if (!dialog) return;
		if (terbuka && !dialog.open) {
			alasan = '';
			galat = '';
			dialog.showModal();
		} else if (!terbuka && dialog.open) {
			dialog.close();
		}
	});

	async function konfirmasi() {
		proses = true;
		galat = '';
		try {
			await onkonfirmasi(alasan.trim());
			terbuka = false;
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
	aria-labelledby="dialog-judul"
	class="dialog"
>
	<h2 id="dialog-judul" class="text-base font-semibold mb-2">{judul}</h2>
	<p class="text-sm whitespace-pre-line" style="color:var(--muted)">{pesan}</p>
	{#if mintaAlasan}
		<label class="block mt-4 text-sm">
			Alasan <span style="color:var(--danger)">*</span>
			<textarea
				bind:value={alasan}
				rows="2"
				class="mt-1 w-full border rounded px-2 py-1.5 text-sm resize-none"
				style="border-color:var(--border)"></textarea>
		</label>
	{/if}
	{#if galat}
		<p class="mt-3 text-sm" style="color:var(--danger)">{galat}</p>
	{/if}
	<div class="mt-5 flex justify-end gap-2">
		<Button onclick={() => (terbuka = false)} disabled={proses}>Batal</Button>
		<Button
			varian={bahaya ? 'bahaya' : 'utama'}
			onclick={konfirmasi}
			disabled={proses || (mintaAlasan && !alasan.trim())}
		>
			{proses ? 'Memproses...' : labelKonfirmasi}
		</Button>
	</div>
</dialog>

<style>
	.dialog {
		width: min(28rem, 90vw);
		padding: 1.25rem;
		border: 1px solid var(--border);
		border-radius: var(--radius-lg);
		background: var(--surface);
		color: var(--text);
		margin: auto;
	}
	.dialog::backdrop {
		background: rgb(17 24 39 / 0.4);
	}
</style>
