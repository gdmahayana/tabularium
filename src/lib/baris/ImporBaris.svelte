<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Impor berkas ke dataset baris bebas: pasangkan kolom, tinjau perbedaannya, lalu simpan. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';
	import {
		api,
		type BerkasBaris,
		type DaftarAcuan,
		type Dataset,
		type HasilBanding,
		type Kolom
	} from '#lib/api';
	import {
		bisaPengenal,
		pisahSatuan,
		tampilTeks,
		miripPengenal,
		periksaTujuan,
		pilihanTipe,
		sebaiknyaTidakDisimpan,
		uraiTipe,
		usulkanTujuan,
		type Tujuan
	} from '#lib/format-baris';
	import { akibatPerbaikan, tautanKualitas } from '#lib/format-kualitas';
	import { bagiPeriode, type BarisBerkas } from '#lib/impor-bantu';
	import { contohPeriode, periksaPeriode } from '#lib/periode';
	import Button from '#lib/ui/Button.svelte';
	import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';

	let {
		dataset,
		path,
		sheet,
		judul,
		dilewati,
		onkembali
	}: {
		dataset: Dataset;
		path: string;
		sheet: string;
		/** Judul kolom seperti tertulis di berkas. */
		judul: Record<string, string>;
		/** Baris jumlah atau catatan yang tidak ikut dibaca. */
		dilewati: string[];
		onkembali: () => void;
	} = $props();

	let langkah = $state<'kolom' | 'tinjau' | 'selesai'>('kolom');
	let baris = $state.raw<BarisBerkas[]>([]);
	let nomor: number[] = [];
	let kolom = $state<Kolom[]>([]);
	let daftar = $state<DaftarAcuan[]>([]);
	let tujuan = $state<Tujuan[]>([]);
	let semuaBaris = $state(false);
	let kolomPeriode = $state('');
	let periode = $state('');
	let pengenal = $state('');

	let bagian = $state.raw<BerkasBaris[]>([]);
	let banding = $state<HasilBanding[]>([]);
	let perbarui = $state(true);
	let hapusHilang = $state(false);
	let alasan = $state('');
	let hasil = $state<{ batch: number[]; baru: number; berubah: number; dihapus: number } | null>(
		null
	);

	let proses = $state(true);
	let galat = $state('');
	let pesan = $state('');
	let dlgBatal = $state(false);

	const berperiode = $derived(dataset.period_type !== 'tanpa_periode');
	const punyaPengenal = $derived(kolom.some((k) => k.role === 'key'));
	const isian = $derived(tujuan.filter((t) => t.kolom !== kolomPeriode));
	const adaPribadi = $derived(
		kolom.some((k) => k.is_personal) || isian.some((t) => t.ke === 'baru' && t.pribadi)
	);
	const calonPengenal = $derived(
		punyaPengenal
			? []
			: isian.filter(
					(t) =>
						t.ke !== 'abaikan' &&
						(t.ke !== 'baru' || t.tipe === 'text' || t.tipe === 'integer') &&
						bisaPengenal(baris, t.kolom, kolomPeriode)
				)
	);
	const jumlah = (f: (h: HasilBanding) => number) => banding.reduce((n, h) => n + f(h), 0);
	const total = $derived({
		baru: jumlah((h) => h.baru),
		sama: jumlah((h) => h.sama),
		berubah: jumlah((h) => h.jumlah_berubah),
		hilang: jumlah((h) => h.jumlah_hilang),
		galat: jumlah((h) => h.jumlah_galat)
	});
	const namaBaru = $derived.by(() => {
		const per: Record<number, HasilBanding['nama_baru'][0]> = {};
		for (const n of banding.flatMap((h) => h.nama_baru)) {
			const ada = per[n.list_id];
			per[n.list_id] = { ...n, nama: [...new Set([...(ada?.nama ?? []), ...n.nama])] };
		}
		return Object.values(per);
	});
	const mengubah = $derived((perbarui && total.berubah > 0) || (hapusHilang && total.hilang > 0));
	const adaKerja = $derived(total.baru > 0 || mengubah);
	const berisi = (h: HasilBanding) =>
		h.baru > 0 || (perbarui && h.jumlah_berubah > 0) || (hapusHilang && h.jumlah_hilang > 0);
	const akibat = $derived(
		banding
			.filter(berisi)
			.map((h) => akibatPerbaikan(h.status ?? 'draf'))
			.find((a) => a !== null) ?? null
	);

	async function bacaBerkas() {
		const t = await api.impor.bacaTabel(path, sheet, undefined, semuaBaris);
		baris = await invoke<BarisBerkas[]>('cmd_baca_jsonl', { path: t.out_path });
		nomor = t.row_numbers;
		if (!baris.length) throw 'Berkas tidak berisi baris data.';
		return t.columns;
	}

	/** Usulan pengenal hanya bila judulnya memang seperti nomor register atau kode. */
	function usulkanPengenal() {
		pengenal = calonPengenal.find((t) => miripPengenal(t.judul))?.kolom ?? '';
	}

	onMount(async () => {
		try {
			const kolomBerkas = await bacaBerkas();
			[kolom, daftar] = await Promise.all([api.baris.kolom(dataset.id), api.acuan.daftar()]);
			const tipe = await api.baris.tebakTipe(baris, kolomBerkas);
			tujuan = usulkanTujuan(kolomBerkas, judul, tipe, kolom);
			// Kolom Tahun tidak ditebak sebagai periode: pada daftar barang bisa berarti tahun perolehan.
			if (berperiode)
				kolomPeriode = tujuan.find((t) => /^(periode|period_value)$/i.test(t.kolom))?.kolom ?? '';
			usulkanPengenal();
		} catch (e) {
			galat = String(e);
		} finally {
			proses = false;
		}
	});

	/** Jalankan satu kerja dengan galat dan tombol yang terkunci selama berjalan. */
	async function kerjakan(kerja: () => Promise<void>) {
		proses = true;
		galat = pesan = '';
		try {
			await kerja();
		} catch (e) {
			galat = String(e);
		} finally {
			proses = false;
		}
	}

	const tinjau = () =>
		kerjakan(async () => {
			const salah =
				periksaTujuan(isian, kolom) ??
				(kolomPeriode || !berperiode ? null : periksaPeriode(dataset.period_type, periode));
			if (salah) throw salah;
			await bacaBerkas();
			const { bagian: per, galat: g } = kolomPeriode
				? bagiPeriode(baris, kolomPeriode, dataset.period_type)
				: {
						bagian: [
							{
								periode: berperiode ? periode.trim() : '',
								baris,
								nomor: baris.map((_, i) => i + 1)
							}
						],
						galat: null
					};
			if (g) throw g.replace(/^Baris (\d+)/, (_, n) => `Baris ${nomor[n - 1]}`);

			// Kolom baru dibuat sekaligus, lalu dipasangkan seperti kolom yang sudah ada.
			const baru = isian.filter((t) => t.ke === 'baru');
			if (baru.length) {
				const id = await api.baris.simpanKolom(
					baru.map((t) => ({
						dataset_id: dataset.id,
						// Kode mengikuti berkas, jadi impor berikutnya terpasang sendiri.
						code: t.kolom,
						...pisahSatuan(t.nama, t.tipe),
						is_key: t.kolom === pengenal,
						is_personal: t.pribadi,
						...uraiTipe(t.tipe)
					}))
				);
				baru.forEach((t, i) => (t.ke = String(id[i])));
				kolom = await api.baris.kolom(dataset.id);
			}
			const lama = kolom.find((k) => String(k.id) === isian.find((t) => t.kolom === pengenal)?.ke);
			if (lama && lama.role === null) {
				await api.baris.simpanKolom([{ ...lama, dataset_id: dataset.id, is_key: true }]);
				kolom = await api.baris.kolom(dataset.id);
			}
			const peta = isian
				.filter((t) => t.ke !== 'abaikan')
				.map((t): [string, number] => [t.kolom, Number(t.ke)]);
			bagian = per.map((b) => ({
				dataset_id: dataset.id,
				period_value: b.periode,
				peta,
				rows: b.baris,
				nomor: b.nomor.map((n) => nomor[n - 1])
			}));
			await bandingkan();
			langkah = 'tinjau';
		});

	async function bandingkan() {
		const h: HasilBanding[] = [];
		for (const b of bagian) h.push(await api.baris.banding(b));
		banding = h;
	}

	const tambahKeDaftar = (n: HasilBanding['nama_baru'][0]) =>
		kerjakan(async () => {
			await api.acuan.tambahBaris(n.list_id, n.nama);
			await bandingkan();
			pesan = `${n.nama.length} nama ditambahkan ke daftar ${n.list_name}.`;
		});

	const simpan = () =>
		kerjakan(async () => {
			const h = { batch: [] as number[], baru: 0, berubah: 0, dihapus: 0 };
			for (const [i, b] of bagian.entries()) {
				if (!berisi(banding[i])) continue;
				try {
					const x = await api.baris.impor(b, {
						perbarui,
						hapus_hilang: hapusHilang,
						alasan,
						buka_revisi: akibatPerbaikan(banding[i].status ?? 'draf') !== null
					});
					h.batch.push(x.batch_id);
					h.baru += x.baru;
					h.berubah += x.berubah;
					h.dihapus += x.dihapus;
				} catch (e) {
					if (!h.batch.length) throw e;
					galat = `Periode ${b.period_value} belum masuk: ${String(e)} Periode sebelumnya sudah tersimpan dan bisa dibatalkan di bawah.`;
					break;
				}
			}
			hasil = h;
			langkah = 'selesai';
		});

	async function batalkan() {
		if (!hasil) return;
		while (hasil.batch.length) {
			await api.baris.batalkan(hasil.batch[hasil.batch.length - 1]);
			hasil.batch.pop();
		}
		onkembali();
	}
</script>

{#if pesan}<p class="mb-4 text-sm text-green-700" role="status">{pesan}</p>{/if}

{#if langkah === 'kolom'}
	<div class="flex flex-col gap-4 text-sm">
		<div>
			<h2 class="font-semibold">Pasangkan kolom ke {dataset.name}</h2>
			<p style="color:var(--muted)">
				Setiap baris berkas menjadi satu baris data. {baris.length
					? `${baris.length} baris terbaca.`
					: ''}
			</p>
		</div>
		{#if tujuan.length}
			{#if dilewati.length}
				<label class="flex items-start gap-2 rounded border p-3" style="border-color:var(--border)">
					<input type="checkbox" bind:checked={semuaBaris} class="mt-1" />
					<span
						>Ikutkan {dilewati.length} baris yang dikira jumlah atau catatan
						<span class="block" style="color:var(--muted)"
							>{dilewati.slice(0, 3).join('; ')}{dilewati.length > 3 ? '; …' : ''}</span
						></span
					>
				</label>
			{/if}
			{#if berperiode}
				<div class="flex flex-wrap items-end gap-3">
					<label class="flex flex-col gap-1">
						<span class="font-medium">Periode</span>
						<select bind:value={kolomPeriode} class="kotak">
							<option value="">Sama untuk semua baris</option>
							{#each tujuan as t (t.kolom)}<option value={t.kolom}>Dari kolom {t.judul}</option
								>{/each}
						</select>
					</label>
					{#if !kolomPeriode}
						<input
							bind:value={periode}
							aria-label="Periode semua baris"
							placeholder={contohPeriode(dataset.period_type)}
							class="kotak periode"
						/>
					{/if}
				</div>
			{/if}
			<div class="rounded-lg border overflow-auto bg-white" style="border-color:var(--border)">
				<table class="w-full">
					<thead class="text-left" style="background:var(--bg)">
						<tr>
							<th scope="col" class="px-3 py-2 font-medium">Kolom di berkas</th>
							<th scope="col" class="px-3 py-2 font-medium">Disimpan ke</th>
							<th scope="col" class="px-3 py-2 font-medium">Nama kolom baru</th>
							<th scope="col" class="px-3 py-2 font-medium">Isinya</th>
							<th scope="col" class="px-3 py-2 font-medium">Pribadi</th>
						</tr>
					</thead>
					<tbody>
						{#each isian as t (t.kolom)}
							<tr class="border-t align-top" style="border-color:var(--border)">
								<td class="px-3 py-2">
									{t.judul}
									{#if sebaiknyaTidakDisimpan( t.judul, tujuan.map((x) => x.judul) )}
										<span class="block text-xs" style="color:#92400e"
											>Data pribadi. Simpan hanya bila memang diperlukan.</span
										>
									{/if}
								</td>
								<td class="px-3 py-2">
									<select bind:value={t.ke} aria-label="Tujuan {t.judul}" class="kotak">
										<option value="abaikan">Tidak disimpan</option>
										<option value="baru">Kolom baru</option>
										{#each kolom as k (k.id)}<option value={String(k.id)}
												>{k.name}{k.role === 'group' ? ' (rincian rekap)' : ''}</option
											>{/each}
									</select>
								</td>
								{#if t.ke === 'baru'}
									<td class="px-3 py-2">
										<input bind:value={t.nama} aria-label="Nama kolom {t.judul}" class="kotak" />
									</td>
									<td class="px-3 py-2">
										<select bind:value={t.tipe} aria-label="Isi kolom {t.judul}" class="kotak">
											{#each pilihanTipe(daftar) as p (p.nilai)}<option value={p.nilai}
													>{p.label}</option
												>{/each}
										</select>
									</td>
									<td class="px-3 py-2 text-center">
										<input
											type="checkbox"
											bind:checked={t.pribadi}
											aria-label="Kolom {t.judul} memuat data pribadi"
										/>
									</td>
								{:else}
									<td colspan="2"></td>
									<td class="px-3 py-2 text-center" style="color:var(--muted)"
										>{kolom.find((k) => String(k.id) === t.ke)?.is_personal ? 'Ya' : ''}</td
									>
								{/if}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
			{#if adaPribadi}
				<p class="max-w-2xl" style="color:var(--muted)">
					Kolom pribadi, misalnya nama dan NIP, hanya tampil di tabel data. Isinya tidak masuk
					riwayat, dasbor, atau paket, dan datasetnya menjadi Terbatas.
				</p>
			{/if}
			{#if !punyaPengenal}
				<label class="flex flex-col gap-1 max-w-md">
					<span class="font-medium">Pengenal baris</span>
					<select bind:value={pengenal} class="kotak">
						<option value="">Tidak ada</option>
						{#each calonPengenal as t (t.kolom)}<option value={t.kolom}>{t.judul}</option>{/each}
					</select>
					<span style="color:var(--muted)"
						>Kolom yang isinya tidak pernah kembar, misalnya nomor register. Tanpa pengenal, baris
						yang diubah di berkas akan masuk sebagai baris baru.</span
					>
				</label>
			{/if}
		{:else if proses}
			<p style="color:var(--muted)">Membaca berkas…</p>
		{/if}
		<div class="flex gap-2">
			<Button onclick={onkembali}>Kembali</Button>
			<Button varian="utama" onclick={tinjau} disabled={proses || !tujuan.length}
				>{proses ? 'Memeriksa…' : 'Tinjau'}</Button
			>
		</div>
	</div>
{:else if langkah === 'tinjau'}
	<div class="flex flex-col gap-4 text-sm">
		<h2 class="font-semibold">
			{total.baru} baris baru, {total.berubah} berubah, {total.sama} sama
			{#if berperiode}
				<span class="font-normal" style="color:var(--muted)"
					>untuk periode {bagian.map((b) => b.period_value).join(', ')}</span
				>
			{/if}
		</h2>
		{#if namaBaru.length}
			<p>Baris dengan nama yang belum dikenal belum dihitung di atas.</p>
		{/if}
		{#if total.galat}
			<div class="rounded border p-3 bg-red-50 text-red-800" style="border-color:#fecaca">
				<p class="font-medium">Perbaiki {total.galat} baris ini di berkas, lalu impor lagi:</p>
				<ul class="mt-1 max-h-48 overflow-y-auto list-disc pl-5">
					{#each banding.flatMap((h) => h.galat) as g, i (i)}<li>{g}</li>{/each}
				</ul>
			</div>
		{/if}
		{#each namaBaru as n (n.list_id)}
			<div class="rounded border p-3 bg-white" style="border-color:var(--border)">
				<p>
					{n.nama.length} nama belum ada di daftar {n.list_name}.
					{n.list_kind === 'umum'
						? 'Tambahkan hanya bila memang baru, bukan salah ketik:'
						: 'Samakan penulisannya di berkas:'}
				</p>
				<p class="mt-1 max-h-32 overflow-y-auto">{n.nama.join(', ')}</p>
				{#if n.list_kind === 'umum'}
					<div class="mt-2">
						<Button onclick={() => tambahKeDaftar(n)} disabled={proses}
							>Tambahkan ke daftar {n.list_name}</Button
						>
					</div>
				{/if}
			</div>
		{/each}
		{#if total.berubah}
			<div class="rounded border bg-white" style="border-color:var(--border)">
				<label class="flex items-center gap-2 px-3 py-2">
					<input type="checkbox" bind:checked={perbarui} /> Perbarui {total.berubah} baris yang isinya
					berubah
				</label>
				<ul
					class="border-t max-h-56 overflow-y-auto px-3 py-2 flex flex-col gap-1"
					style="border-color:var(--border)"
				>
					{#each banding.flatMap((h) => h.berubah) as b, i (i)}
						<li>
							<span class="font-medium">{b.sebutan}:</span>
							{b.beda
								.map((x) => {
									const k = kolom.find((k) => k.name === x.kolom);
									return `${x.kolom} ${tampilTeks(k, x.lama)} menjadi ${tampilTeks(k, x.baru)}`;
								})
								.join('; ')}
						</li>
					{/each}
				</ul>
			</div>
		{/if}
		{#if total.hilang}
			<label
				class="flex items-start gap-2 rounded border px-3 py-2 bg-white"
				style="border-color:var(--border)"
			>
				<input type="checkbox" bind:checked={hapusHilang} class="mt-1" />
				<span
					>Hapus {total.hilang} baris tersimpan yang tidak ada di berkas ini
					<span class="block" style="color:var(--muted)"
						>{banding
							.flatMap((h) => h.hilang)
							.slice(0, 5)
							.join(', ')}{total.hilang > 5 ? ', …' : ''}</span
					></span
				>
			</label>
		{/if}
		{#if mengubah}
			<label class="flex flex-col gap-1 max-w-md">
				<span class="font-medium">Alasan perubahan</span>
				<input
					bind:value={alasan}
					class="kotak"
					placeholder="mis. hasil inventarisasi semester 2"
				/>
			</label>
		{/if}
		{#if akibat}<p class="rounded px-3 py-2" style="background:#fffbeb;color:#92400e">
				{akibat}
			</p>{/if}
		{#if !adaKerja && !total.galat && !namaBaru.length}
			<p>Tidak ada yang perlu disimpan. Isi berkas sudah sama dengan yang tersimpan.</p>
		{/if}
		<div class="flex gap-2">
			<Button onclick={() => (langkah = 'kolom')} disabled={proses}>Kembali</Button>
			<Button
				varian="utama"
				onclick={simpan}
				disabled={proses ||
					!adaKerja ||
					total.galat > 0 ||
					namaBaru.length > 0 ||
					(mengubah && !alasan.trim())}
				>{proses ? 'Menyimpan…' : akibat ? 'Buka revisi dan simpan' : 'Simpan'}</Button
			>
		</div>
	</div>
{:else if hasil}
	<div class="flex flex-col gap-4 text-sm">
		<p class="p-4 bg-green-50 border border-green-200 rounded text-green-800" role="status">
			{[
				hasil.baru ? `${hasil.baru} baris ditambahkan` : '',
				hasil.berubah ? `${hasil.berubah} diperbarui` : '',
				hasil.dihapus ? `${hasil.dihapus} dihapus` : ''
			]
				.filter(Boolean)
				.join(', ')}. Rekapnya sudah dihitung.
		</p>
		<div class="flex flex-wrap gap-2">
			<a
				href="/katalog/{dataset.id}?tab=data&periode={encodeURIComponent(
					bagian[0]?.period_value ?? ''
				)}"
				class="tautan">Lihat data</a
			>
			<a href="/katalog/{dataset.id}?tab=rekap" class="tautan">Atur rekap</a>
			<a href={tautanKualitas(dataset.id, bagian[0]?.period_value ?? '')} class="tautan"
				>Periksa kualitas data</a
			>
			<Button varian="teks" onclick={() => (dlgBatal = true)}>Batalkan impor ini</Button>
		</div>
	</div>
{/if}

<!-- Di dekat tombol, supaya terlihat walau daftar kolomnya panjang. -->
{#if galat}
	<p class="mt-4 p-3 bg-red-50 border border-red-200 rounded text-sm text-red-700" role="alert">
		{galat}
	</p>
{/if}

<ConfirmDialog
	bind:terbuka={dlgBatal}
	judul="Batalkan impor?"
	pesan="Baris yang ditambahkan, diperbarui, atau dihapus oleh impor ini dikembalikan seperti sebelumnya. Kolom yang baru dibuat tetap ada."
	labelKonfirmasi="Batalkan impor"
	bahaya
	onkonfirmasi={batalkan}
/>

<style>
	.kotak {
		width: 100%;
		border: 1px solid var(--border);
		border-radius: 0.25rem;
		padding: 0.375rem 0.5rem;
		background: #fff;
	}
	.periode {
		width: 8rem;
	}
	.tautan {
		padding: 0.375rem 0.75rem;
		border: 1px solid var(--border);
		border-radius: var(--radius);
		background: var(--surface);
	}
</style>
