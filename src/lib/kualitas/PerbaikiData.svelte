<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Tabel wilayah x variabel yang bisa diubah. Perubahan ditampung dulu, lalu disimpan sekali
     dengan alasan lewat DialogPerbaikan. -->
<script lang="ts">
	import { enterPindah } from '#lib/pindah-sel';
	import { api, type BarisTabel, type TabelPerbaikan, type VariabelTabel } from '#lib/api';
	import Button from '#lib/ui/Button.svelte';
	import DialogPerbaikan from './DialogPerbaikan.svelte';
	import { jagaIsian } from '#lib/belum-simpan.svelte';
	import { pesanTempel, sebarkan, selTempelan } from '#lib/tempel';
	import { bacaIsian, berubah, tampilNilai, teksSel, type Perubahan } from '#lib/format-kualitas';

	let {
		datasetId,
		periode,
		status,
		cari = $bindable(''),
		sorot = [],
		bermasalah,
		jumlahUbah = $bindable(0),
		ondisimpan
	}: {
		datasetId: number;
		periode: string;
		status: string;
		/** Saringan nama wilayah. */
		cari?: string;
		/** Id variabel yang disorot dari temuan yang sedang diperbaiki. */
		sorot?: number[];
		/** Id wilayah yang punya temuan. */
		bermasalah: Set<number>;
		jumlahUbah?: number;
		ondisimpan: (diubah: number) => Promise<void>;
	} = $props();

	let tabel = $state<TabelPerbaikan | null>(null);
	let isian = $state<Record<string, string>>({});
	let hanyaTemuan = $state(false);
	let dlg = $state(false);
	let galat = $state('');
	let kabarTempel = $state('');

	const kunci = (b: BarisTabel, v: VariabelTabel) => `${b.unit_id}:${v.id}`;

	async function muat() {
		galat = '';
		try {
			tabel = await api.perbaikan.tabel(datasetId, periode);
		} catch (e) {
			galat = String(e);
		}
	}
	muat();

	const tampil = $derived.by(() => {
		const q = cari.trim().toLowerCase();
		return (tabel?.baris ?? []).filter(
			(b) =>
				(!hanyaTemuan || bermasalah.has(b.unit_id)) &&
				(q === '' || namaLengkap(b).toLowerCase().includes(q))
		);
	});

	function namaLengkap(b: BarisTabel) {
		if (b.unit_level === 'kecamatan') return `Kec. ${b.unit_name}`;
		return b.unit_level === 'desa' && b.induk ? `${b.unit_name}, Kec. ${b.induk}` : b.unit_name;
	}

	/** Semua sel yang berubah, termasuk yang sedang tidak tampil karena saringan. */
	const olahan = $derived.by(() => {
		const perubahan: Perubahan[] = [];
		const salah: Record<string, string> = {};
		for (const b of tabel?.baris ?? []) {
			for (const v of tabel?.variabel ?? []) {
				const teks = isian[kunci(b, v)];
				if (teks === undefined) continue;
				const baru = bacaIsian(teks, v.data_type);
				if ('galat' in baru) {
					salah[kunci(b, v)] = baru.galat;
					continue;
				}
				const sel = b.nilai[v.id];
				if (!berubah(sel, baru)) continue;
				perubahan.push({
					unit_name: namaLengkap(b),
					variable_name: v.name,
					lama: tampilNilai(sel?.status, sel?.nilai),
					item: { variable_id: v.id, unit_id: b.unit_id, ...baru }
				});
			}
		}
		return { perubahan, salah };
	});
	const diubah = $derived(
		new Set(olahan.perubahan.map((p) => `${p.item.unit_id}:${p.item.variable_id}`))
	);
	const jumlahSalah = $derived(Object.keys(olahan.salah).length);
	jagaIsian(() => olahan.perubahan.length + jumlahSalah > 0);
	$effect(() => {
		jumlahUbah = olahan.perubahan.length + jumlahSalah;
	});

	/** Tempelan beberapa sel dari Excel disebar ke kanan dan ke bawah. */
	function tempel(e: ClipboardEvent, b: BarisTabel, v: VariabelTabel) {
		const sel = selTempelan(e.clipboardData?.getData('text/plain') ?? '');
		if (!sel) return;
		e.preventDefault();
		const variabel = tabel?.variabel ?? [];
		const h = sebarkan(
			sel,
			{ baris: tampil.indexOf(b), kolom: variabel.indexOf(v) },
			{ baris: tampil.length, kolom: variabel.length },
			(r, k, teks) => {
				isian[kunci(tampil[r], variabel[k])] = teks;
				return true;
			}
		);
		kabarTempel = pesanTempel(h);
	}

	/** Pilihan isian untuk variabel kategori: nilai yang sudah dipakai di kolom itu. */
	function pilihan(v: VariabelTabel): string[] {
		if (v.data_type !== 'category') return [];
		const nilai = (tabel?.baris ?? []).flatMap((b) => {
			const sel = b.nilai[v.id];
			return sel?.status === 'terisi' && sel.nilai !== null ? [String(sel.nilai)] : [];
		});
		return [...new Set(nilai)].sort();
	}

	async function selesai(n: number) {
		isian = {};
		kabarTempel = '';
		await muat();
		await ondisimpan(n);
	}
</script>

{#if galat}<p class="text-sm text-red-700" role="alert">{galat}</p>{/if}
{#if tabel}
	<div class="flex flex-wrap items-center gap-4 mb-2 text-sm">
		<input
			type="search"
			bind:value={cari}
			placeholder="Cari baris"
			aria-label="Cari baris"
			class="border rounded px-2 py-1.5 w-64 bg-white"
			style="border-color:var(--border)"
		/>
		<label class="flex items-center gap-2">
			<input type="checkbox" bind:checked={hanyaTemuan} /> Hanya yang punya temuan
		</label>
		<span style="color:var(--muted)">{tampil.length} baris</span>
	</div>
	<div
		class="border rounded-lg overflow-auto max-h-[60vh] bg-white"
		style="border-color:var(--border)"
	>
		<table class="text-sm w-full border-separate border-spacing-0">
			<thead>
				<tr>
					<th
						scope="col"
						class="sticky top-0 left-0 z-20 text-left px-3 py-2 font-medium border-b"
						style="background:var(--bg);border-color:var(--border)">Baris</th
					>
					{#each tabel.variabel as v (v.id)}
						<th
							scope="col"
							class="sticky top-0 z-10 text-left px-3 py-2 font-medium border-b min-w-32 align-bottom"
							style="background:{sorot.includes(v.id)
								? '#fef3c7'
								: 'var(--bg)'};border-color:var(--border)"
							>{v.name}{#if v.unit}<span class="font-normal ml-1" style="color:var(--muted)"
									>({v.unit})</span
								>{/if}</th
						>
					{/each}
				</tr>
			</thead>
			<tbody>
				{#each tampil as b (b.unit_id)}
					<tr>
						<th
							scope="row"
							class="sticky left-0 z-10 bg-white text-left px-3 py-1 font-normal border-b whitespace-nowrap"
							style="border-color:var(--border)"
							>{b.unit_level === 'kecamatan'
								? namaLengkap(b)
								: b.unit_name}{#if b.unit_level === 'desa' && b.induk}<span
									class="text-xs"
									style="color:var(--muted)">, {b.induk}</span
								>{/if}</th
						>
						{#each tabel.variabel as v (v.id)}
							{@const kk = kunci(b, v)}
							<td class="px-1.5 py-1 border-b" style="border-color:var(--border)">
								<input
									value={isian[kk] ?? teksSel(b.nilai[v.id])}
									oninput={(e) => (isian[kk] = e.currentTarget.value)}
									onpaste={(e) => tempel(e, b, v)}
									onkeydown={enterPindah}
									aria-label="{v.name}, {b.unit_name}"
									aria-invalid={olahan.salah[kk] ? 'true' : undefined}
									title={olahan.salah[kk]}
									placeholder={b.nilai[v.id] ? 'Kosong' : '—'}
									list={v.data_type === 'category' ? `pilihan-${v.id}` : undefined}
									class="w-full rounded border px-1.5 py-1 {olahan.salah[kk]
										? 'border-red-500 bg-red-50'
										: diubah.has(kk)
											? 'border-blue-400 bg-blue-50'
											: 'border-transparent hover:border-gray-300'}"
								/>
								{#if olahan.salah[kk]}<span class="text-xs text-red-700">{olahan.salah[kk]}</span
									>{/if}
							</td>
						{/each}
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
	{#each tabel.variabel as v (v.id)}
		{#if v.data_type === 'category'}
			<datalist id="pilihan-{v.id}">
				{#each pilihan(v) as p (p)}<option value={p}></option>{/each}
			</datalist>
		{/if}
	{/each}
	{#if kabarTempel}<p class="text-sm mt-3" role="status">{kabarTempel}</p>{/if}
	<div class="flex flex-wrap items-center justify-between gap-3 mt-3 text-sm">
		<p style="color:var(--muted)">
			Sel yang dikosongkan dicatat sebagai Kosong, bukan nol. Bila perlu, ketik “Tidak berlaku” atau
			“Tidak diketahui”.
		</p>
		<div class="flex items-center gap-2">
			{#if jumlahSalah}<span class="text-red-700">{jumlahSalah} isian belum benar</span>{/if}
			{#if jumlahUbah}<Button
					onclick={() => {
						isian = {};
						kabarTempel = '';
					}}>Batalkan perubahan</Button
				>{/if}
			<Button
				varian="utama"
				disabled={olahan.perubahan.length === 0 || jumlahSalah > 0}
				onclick={() => (dlg = true)}
				>{olahan.perubahan.length
					? `Tinjau ${olahan.perubahan.length} perubahan`
					: 'Belum ada perubahan'}</Button
			>
		</div>
	</div>
	<DialogPerbaikan
		bind:terbuka={dlg}
		{datasetId}
		{periode}
		{status}
		perubahan={olahan.perubahan}
		onselesai={selesai}
	/>
{:else if !galat}
	<p class="text-sm" style="color:var(--muted)">Memuat…</p>
{/if}
