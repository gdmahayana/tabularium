<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Dialog memindahkan status satu dataset-periode; dibuka dari Persetujuan, Katalog, dan Beranda. -->
<script lang="ts">
	import { profil } from '#lib/profil.svelte';
	import { api, type DatasetPeriod } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import type { Langkah } from '#lib/status';
	import { hariIni } from '#lib/format';
	import { tautanKualitas } from '#lib/format-kualitas';

	let {
		aksi = $bindable(null),
		nama = '',
		onselesai
	}: {
		/** Periode dan langkah yang diambil; diisi untuk membuka dialog. */
		aksi: { p: DatasetPeriod; l: Langkah } | null;
		/** Nama dataset, bila dialog dibuka dari daftar beberapa dataset. */
		nama?: string;
		onselesai: (p: DatasetPeriod) => void | Promise<void>;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	const kosong = () => ({
		reason: '',
		actor_name: '',
		actor_position: profil.approver_position,
		decided_at: hariIni(),
		evidence_ref: ''
	});
	let f = $state(kosong());
	let fGalat = $state('');
	let proses = $state(false);

	$effect(() => {
		if (!aksi || !dialog || dialog.open) return;
		f = kosong();
		fGalat = '';
		dialog.showModal();
	});

	async function kirim(e: SubmitEvent) {
		e.preventDefault();
		if (!aksi) return;
		proses = true;
		fGalat = '';
		const { p, l } = aksi;
		const perlu = l.isian;
		try {
			await api.periode.pindah({
				dataset_id: p.dataset_id,
				period_value: p.period_value,
				to_status: l.ke,
				reason: f.reason,
				actor_name: perlu.includes('peninjau') ? f.actor_name : null,
				actor_position: perlu.includes('peninjau') ? f.actor_position : null,
				decided_at: perlu.includes('tanggal') ? f.decided_at : null,
				evidence_ref: perlu.includes('bukti') ? f.evidence_ref : null
			});
			dialog?.close();
			await onselesai(p);
		} catch (err) {
			fGalat = String(err);
		} finally {
			proses = false;
		}
	}
</script>

<dialog
	bind:this={dialog}
	aria-labelledby="judul-dlg-status"
	class="rounded-lg p-0 w-[560px] max-w-[95vw] m-auto"
	onclose={() => (aksi = null)}
>
	{#if aksi}
		<form class="flex flex-col" onsubmit={kirim}>
			<div class="px-5 pt-4 pb-3 border-b" style="border-color:var(--border)">
				<h2 id="judul-dlg-status" class="text-base font-semibold">
					{aksi.l.label}: {nama ? `${nama} ` : 'periode '}{aksi.p.period_value}
				</h2>
				<p class="text-sm mt-1" style="color:var(--muted)">{aksi.l.keterangan}</p>
			</div>
			<div class="px-5 py-4 flex flex-col gap-3 text-sm">
				{#if aksi.l.isian.includes('peninjau')}
					<div class="grid grid-cols-2 gap-3">
						<label class="flex flex-col gap-1"
							><span class="font-medium">Nama peninjau</span>
							<input
								required
								bind:value={f.actor_name}
								class="border rounded px-2 py-1.5"
								style="border-color:var(--border)"
							/></label
						>
						<label class="flex flex-col gap-1"
							><span class="font-medium">Jabatan</span>
							<input
								required
								bind:value={f.actor_position}
								class="border rounded px-2 py-1.5"
								style="border-color:var(--border)"
							/></label
						>
					</div>
				{/if}
				{#if aksi.l.isian.includes('tanggal')}
					<label class="flex flex-col gap-1"
						><span class="font-medium">Tanggal keputusan</span>
						<input
							type="date"
							required
							bind:value={f.decided_at}
							class="border rounded px-2 py-1.5 w-48"
							style="border-color:var(--border)"
						/></label
					>
				{/if}
				{#if aksi.l.isian.includes('bukti')}
					<label class="flex flex-col gap-1"
						><span class="font-medium">Rujukan bukti</span>
						<input
							required
							bind:value={f.evidence_ref}
							placeholder={aksi.l.ke === 'disetujui'
								? 'mis. nomor nota dinas atau disposisi'
								: 'mis. nomor laporan portal atau nama berkas tangkapan layar'}
							class="border rounded px-2 py-1.5"
							style="border-color:var(--border)"
						/></label
					>
				{/if}
				<label class="flex flex-col gap-1"
					><span class="font-medium">Alasan atau catatan</span>
					<textarea
						required
						rows="2"
						bind:value={f.reason}
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"></textarea></label
				>
				{#if fGalat}
					<p class="text-red-700" role="alert">
						{fGalat}
						{#if aksi.l.ke === 'diperiksa'}
							<a
								class="underline"
								href={fGalat.includes('etadata')
									? `/katalog/${aksi.p.dataset_id}?tab=metadata`
									: tautanKualitas(aksi.p.dataset_id, aksi.p.period_value)}
								>{fGalat.includes('etadata') ? 'Lengkapi metadata' : 'Buka Kualitas Data'}</a
							>
						{:else if aksi.l.ke === 'diserahkan'}
							<a class="underline" href="/paket">Buka Paket serah data</a>
						{/if}
					</p>
				{/if}
			</div>
			<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
				<Button onclick={() => dialog?.close()}>Batal</Button>
				<Button varian={aksi.l.mundur ? 'bahaya' : 'utama'} type="submit" disabled={proses}
					>{proses ? 'Menyimpan…' : aksi.l.label}</Button
				>
			</div>
		</form>
	{/if}
</dialog>
