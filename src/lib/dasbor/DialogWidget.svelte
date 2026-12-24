<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Dialog tambah atau ubah widget: pilih indikator, bentuk, ukuran, dan judul. -->
<script lang="ts">
	import type { Indicator, Widget, WidgetInput, JenisWidget, UkuranWidget } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import { labelBentuk } from '#lib/format-dasbor';

	let {
		terbuka = $bindable(false),
		indikator,
		kelompok,
		awal = null,
		utama = null,
		onsimpan
	}: {
		terbuka?: boolean;
		indikator: Indicator[];
		/** Nama dataset per id indikator, untuk mengelompokkan pilihan. */
		kelompok: Record<number, string>;
		awal?: Widget | null;
		/** Nama dataset yang sedang dibuka di Beranda; indikator dataset lain disembunyikan dulu. */
		utama?: string | null;
		onsimpan: (input: WidgetInput) => Promise<void>;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();
	let kind = $state<JenisWidget>('kartu');
	let size = $state<UkuranWidget>('kecil');
	let title = $state('');
	let pilihan = $state<number[]>([]);
	let galat = $state('');
	let proses = $state(false);
	let lintas = $state(false);

	const UKURAN_BAWAAN: Record<JenisWidget, UkuranWidget> = {
		kartu: 'kecil',
		batang: 'sedang',
		tren: 'sedang',
		tabel: 'lebar'
	};

	$effect(() => {
		if (!dialog) return;
		if (terbuka && !dialog.open) {
			kind = awal?.kind ?? 'kartu';
			size = awal?.size ?? 'kecil';
			title = awal?.title ?? '';
			pilihan = awal ? [...awal.indicator_ids] : [];
			galat = '';
			lintas = pilihan.some((id) => utama !== null && kelompok[id] !== utama);
			dialog.showModal();
		} else if (!terbuka && dialog.open) dialog.close();
	});

	const grup = $derived.by(() => {
		const g = new Map<string, Indicator[]>();
		for (const i of indikator) {
			const k = kelompok[i.id] ?? 'Lainnya';
			g.set(k, [...(g.get(k) ?? []), i]);
		}
		const semua = [...g.entries()].sort(([a], [b]) => (a === utama ? -1 : b === utama ? 1 : 0));
		return utama === null || lintas ? semua : semua.filter(([n]) => n === utama);
	});

	function ganti(id: number, on: boolean) {
		if (kind !== 'tabel') pilihan = on ? [id] : [];
		else pilihan = on ? [...pilihan.filter((x) => x !== id), id] : pilihan.filter((x) => x !== id);
	}

	function gantiBentuk(k: JenisWidget) {
		kind = k;
		size = UKURAN_BAWAAN[k];
		if (k !== 'tabel' && pilihan.length > 1) pilihan = pilihan.slice(0, 1);
	}

	async function simpan() {
		galat = '';
		if (pilihan.length === 0) {
			galat = 'Pilih minimal satu indikator.';
			return;
		}
		proses = true;
		try {
			await onsimpan({ kind, size, title: title.trim() || null, indicator_ids: pilihan });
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
	aria-labelledby="judul-dlg-widget"
	class="rounded-lg p-0 w-[640px] max-w-[95vw] m-auto"
>
	<form
		method="dialog"
		class="flex flex-col max-h-[85vh]"
		onsubmit={(e) => {
			e.preventDefault();
			simpan();
		}}
	>
		<div class="px-5 pt-4 pb-3 border-b" style="border-color:var(--border)">
			<h2 id="judul-dlg-widget" class="text-base font-semibold">
				{awal ? 'Ubah widget' : 'Tambah widget'}
			</h2>
			<p class="text-sm" style="color:var(--muted)">Pilih bentuk tampilan, lalu indikatornya.</p>
		</div>
		<div class="px-5 py-4 overflow-y-auto flex flex-col gap-4">
			<fieldset>
				<legend class="text-sm font-medium mb-2">Bentuk</legend>
				<div class="grid grid-cols-2 gap-2">
					{#each ['kartu', 'batang', 'tren', 'tabel'] as const as k (k)}
						<label
							class="flex items-center gap-2 border rounded px-3 py-2 text-sm cursor-pointer {kind ===
							k
								? 'border-blue-600 bg-blue-50'
								: ''}"
							style={kind === k ? '' : 'border-color:var(--border)'}
						>
							<input
								type="radio"
								name="bentuk"
								checked={kind === k}
								onchange={() => gantiBentuk(k)}
							/>
							{labelBentuk(k)}
						</label>
					{/each}
				</div>
			</fieldset>
			<fieldset>
				<legend class="text-sm font-medium mb-1"
					>Indikator {kind === 'tabel'
						? '(boleh lebih dari satu, maks. 8; urutan kolom = urutan dipilih)'
						: ''}</legend
				>
				{#if utama !== null}
					<label class="flex items-center gap-2 text-xs mb-2" style="color:var(--muted)">
						<input type="checkbox" bind:checked={lintas} />
						Tampilkan juga indikator dataset lain (widget lintas dataset)
					</label>
				{/if}
				<div class="border rounded max-h-64 overflow-y-auto" style="border-color:var(--border)">
					{#each grup as [nama, daftar] (nama)}
						<div
							class="px-3 pt-2 pb-1 text-[11px] font-semibold uppercase tracking-wide"
							style="color:var(--muted)"
						>
							{nama}
						</div>
						{#each daftar as i (i.id)}
							<label class="flex items-center gap-2 px-3 py-1.5 text-sm hover:bg-gray-50">
								<input
									type={kind === 'tabel' ? 'checkbox' : 'radio'}
									name="indikator"
									checked={pilihan.includes(i.id)}
									onchange={(e) => ganti(i.id, (e.currentTarget as HTMLInputElement).checked)}
								/>
								{i.name}
							</label>
						{/each}
					{/each}
				</div>
			</fieldset>
			<div class="grid grid-cols-2 gap-3">
				<label class="text-sm flex flex-col gap-1">
					<span class="font-medium">Ukuran</span>
					<select
						bind:value={size}
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"
					>
						<option value="kecil">Kecil (seperempat lebar)</option>
						<option value="sedang">Sedang (setengah lebar)</option>
						<option value="lebar">Lebar (penuh)</option>
					</select>
				</label>
				<label class="text-sm flex flex-col gap-1">
					<span class="font-medium">Judul (opsional)</span>
					<input
						bind:value={title}
						placeholder="Dibuat otomatis bila kosong"
						class="border rounded px-2 py-1.5"
						style="border-color:var(--border)"
					/>
				</label>
			</div>
			{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
		</div>
		<div class="px-5 py-3 border-t flex justify-end gap-2" style="border-color:var(--border)">
			<Button onclick={() => (terbuka = false)}>Batal</Button>
			<Button varian="utama" type="submit" disabled={proses}
				>{proses ? 'Menyimpan…' : 'Simpan'}</Button
			>
		</div>
	</form>
</dialog>
