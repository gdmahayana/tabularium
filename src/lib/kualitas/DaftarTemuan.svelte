<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Temuan validasi per aturan. Galat diperbaiki; peringatan diperbaiki atau diberi catatan. -->
<script lang="ts">
	import { api, type HasilPeriksa, type Temuan } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import EmptyState from '#lib/ui/EmptyState.svelte';
	import { kelompokkan, type KelompokTemuan } from '#lib/format-kualitas';

	let {
		hasil,
		onperbaiki,
		onberubah
	}: {
		hasil: HasilPeriksa;
		onperbaiki: (t: Temuan) => void;
		onberubah: () => Promise<void>;
	} = $props();

	const kelompok = $derived(kelompokkan(hasil.temuan));
	const bisaCatat = $derived(hasil.periode.status === 'draf');
	/** Kunci temuan yang sedang diberi catatan; lebih dari satu bila satu kelompok sekaligus. */
	let dicatat = $state<string[]>([]);
	let formDi = $state('');
	let teks = $state('');
	let galat = $state('');

	function mulai(di: string, temuan: Temuan[]) {
		formDi = di;
		dicatat = temuan.map((t) => t.key);
		teks = temuan.length === 1 ? (temuan.at(0)?.note ?? '') : '';
		galat = '';
	}

	async function simpan(e: SubmitEvent) {
		e.preventDefault();
		try {
			await api.kualitas.simpanCatatan(
				hasil.periode.dataset_id,
				hasil.periode.period_value,
				dicatat,
				teks
			);
			formDi = '';
			await onberubah();
		} catch (err) {
			galat = String(err);
		}
	}

	const belum = (k: KelompokTemuan) => k.temuan.filter((t) => !t.note);
	const idKelompok = (k: KelompokTemuan) => `${k.rule_id}|${k.severity}`;
</script>

{#snippet formCatatan()}
	<form class="flex flex-wrap items-center gap-2 py-1" onsubmit={simpan}>
		<!-- svelte-ignore a11y_autofocus -->
		<input
			autofocus
			bind:value={teks}
			aria-label="Catatan tindak lanjut"
			placeholder="mis. sudah dikonfirmasi ke desa, nilainya benar"
			class="border rounded px-2 py-1 text-sm flex-1 min-w-60"
			style="border-color:var(--border)"
		/>
		<Button varian="utama" type="submit"
			>{dicatat.length > 1 ? `Simpan untuk ${dicatat.length} temuan` : 'Simpan'}</Button
		>
		<Button varian="teks" onclick={() => (formDi = '')}>Batal</Button>
		{#if galat}<p class="text-sm text-red-700 w-full" role="alert">{galat}</p>{/if}
	</form>
{/snippet}

{#if kelompok.length === 0}
	<EmptyState judul="Tidak ada temuan">Semua aturan terpenuhi untuk periode ini.</EmptyState>
{:else}
	<div class="flex flex-col gap-3">
		{#each kelompok as k (idKelompok(k))}
			<details
				open={k.severity === 'fail' || k.tanpaCatatan > 0}
				class="rounded-lg border bg-white"
				style="border-color:var(--border)"
			>
				<summary class="px-4 py-2.5 cursor-pointer text-sm">
					<span
						class="px-2 py-0.5 rounded-full text-xs font-medium mr-2 {k.severity === 'fail'
							? 'bg-red-100 text-red-800'
							: 'bg-amber-100 text-amber-900'}"
						>{k.temuan.length} {k.severity === 'fail' ? 'galat' : 'peringatan'}</span
					>
					<span class="font-medium">{k.judul}</span>
				</summary>
				<div class="border-t px-4 py-2" style="border-color:var(--border)">
					{#if k.severity === 'warning' && bisaCatat && belum(k).length > 1}
						{#if formDi === idKelompok(k)}
							{@render formCatatan()}
						{:else}
							<Button varian="teks" onclick={() => mulai(idKelompok(k), belum(k))}
								>Beri catatan yang sama untuk {belum(k).length} temuan</Button
							>
						{/if}
					{/if}
					<ul class="max-h-96 overflow-y-auto">
						{#each k.temuan as t (t.key)}
							<li class="py-2 border-t first:border-t-0 text-sm" style="border-color:var(--border)">
								<div class="flex items-start justify-between gap-4">
									<div>
										{#if t.unit_name}<strong class="font-medium">{t.unit_name}.</strong>{/if}
										{t.message}
										{#if t.note}
											<p style="color:var(--muted)">Catatan: {t.note}</p>
										{/if}
									</div>
									<div class="flex shrink-0">
										{#if t.severity === 'warning' && bisaCatat}
											<Button varian="teks" onclick={() => mulai(t.key, [t])}
												>{t.note ? 'Ubah catatan' : 'Beri catatan'}</Button
											>
										{/if}
										{#if t.unit_id !== null}
											<Button varian="teks" onclick={() => onperbaiki(t)}>Perbaiki</Button>
										{/if}
									</div>
								</div>
								{#if formDi === t.key}{@render formCatatan()}{/if}
							</li>
						{/each}
					</ul>
				</div>
			</details>
		{/each}
	</div>
{/if}
