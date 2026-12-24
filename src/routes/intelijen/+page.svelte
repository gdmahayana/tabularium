<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Indikator: kelola definisi dan MS-Ind. Hasil dihitung otomatis dan tampil di Beranda. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type DampakIndikator, type Indicator, type IndicatorInput, type IndicatorMetadata, type Variable,
           type Dataset, type PilihanMetadata, type PilihanHitung, type ItemArsip } from '#lib/api';
  import { page } from '$app/state';
  import DialogDampak from '#lib/DialogDampak.svelte';
  import ImporIsian from '#lib/ImporIsian.svelte';
  import Button from '#lib/ui/Button.svelte';
  import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
  import DaftarArsip from '#lib/arsip/DaftarArsip.svelte';
  import { pesanArsip } from '#lib/format-arsip';
  import { jagaIsian, tanyaDulu } from '#lib/belum-simpan.svelte';
  import { formatNilai } from '#lib/format-dasbor';
  import { barisSumber, hitunganPertama, keSumber, periksaSumber, pilihHitungan, pilihVariabel,
           sumberDari, uraianHitungan, type BarisSumber } from '#lib/format-indikator';

  let indicators = $state<Indicator[]>([]);
  let datasets   = $state<Dataset[]>([]);
  let arsip      = $state<ItemArsip[]>([]);
  let variables  = $state<Record<number, Variable[]>>({});
  let loading    = $state(true);
  let error      = $state('');
  let cari       = $state('');
  let pilih      = $state<number | null>(null);

  let tampil_form  = $state(false);
  let edit_id      = $state<number | null>(null);
  let form_loading = $state(false);
  let form_error   = $state('');

  const FORM_KOSONG = {
    code: '', name: '', definition: '', interpretation: '', unit: '', formula: '', aggregation_rule: 'sum',
  };
  let form = $state({ ...FORM_KOSONG });
  /** Bilangan yang dipakai rumus: variabel dari dataset mana pun, atau jumlah baris daftar acuan. */
  let sumber = $state<BarisSumber[]>([]);
  let hitungan = $state<PilihanHitung[]>([]);
  const daftarAcuan = $derived([...new Map(hitungan.map(h => [h.list_id, h.list_name]))]);

  // Detail yang sedang diubah (nama/definisi/interpretasi/satuan + MS-Ind).
  const MS_KOSONG: IndicatorMetadata = {
    concept: null, method_text: null, measure: null, presentation_classification: null,
    is_composite: false, builder_indicators: null, producing_activity: null,
    estimation_level: null, is_public: true, legal_basis: null,
  };
  let detail = $state({ name: '', definition: '', interpretation: '', unit: '' });
  let ms = $state<IndicatorMetadata>({ ...MS_KOSONG });
  let hasil_terakhir = $state<{ period: string; nilai: number | null; wilayah: string } | null>(null);
  let simpan_pesan = $state('');
  let simpan_galat = $state('');
  let menyimpan = $state(false);

  /** Isi rincian yang terakhir dimuat atau disimpan; null selama masih dimuat. */
  let tersimpan: string | null = null;
  const sidik = () => JSON.stringify([detail, ms].map(o => Object.values(o).map(v => (typeof v === 'string' ? v.trim() : v) || null)));
  jagaIsian(() => tersimpan !== null && sidik() !== tersimpan);

  let ukuran = $state<PilihanMetadata[]>([]);
  const CARA: Record<string, string> = {
    sum: 'jumlah nilai', count: 'banyaknya baris yang berisi', count_text: 'banyaknya baris dengan isian',
  };

  async function muat() {
    loading = true; error = '';
    try {
      [indicators, datasets, hitungan, ukuran, arsip] = await Promise.all([
        api.indicator.daftar(), api.dataset.daftar(), api.acuan.pilihanHitung(),
        api.metadata.pilihan().then(p => p.filter(x => x.kind === 'ukuran')),
        api.arsip.daftar().then(a => a.indikator),
      ]);
      for (const d of datasets) variables[d.id] = await api.variable.daftar(d.id);
      if (pilih === null || !indicators.some(i => i.id === pilih)) {
        const minta = Number(page.url.searchParams.get('indikator'));
        const awal = indicators.find(i => i.id === minta) ?? indicators.find(i => i.code === 'indeks_desa_persen_mandiri') ?? indicators[0];
        if (awal) await pilihIndikator(awal.id);
        else { pilih = null; tersimpan = null; }
      }
    } catch (e) { error = String(e); }
    finally { loading = false; }
  }

  function varInfo(id: number): { v: Variable | undefined; ds: Dataset | undefined } {
    for (const d of datasets) {
      const v = variables[d.id]?.find(x => x.id === id);
      if (v) return { v, ds: d };
    }
    return { v: undefined, ds: undefined };
  }

  /** Dataset tempat variabel indikator berasal, tanpa pengulangan. */
  function datasetDari(ind: Indicator): Dataset[] {
    const asal = ind.variables.map(v => varInfo(v.variable_id).ds).filter(d => d !== undefined);
    return [...new Map(asal.map(d => [d.id, d])).values()];
  }

  const kelompok = $derived.by(() => {
    const q = cari.trim().toLowerCase();
    const g = new Map<string, Indicator[]>();
    for (const i of indicators) {
      if (q && !i.name.toLowerCase().includes(q)) continue;
      const asal = datasetDari(i);
      const nama = asal.length > 1 ? 'Lintas dataset' : (asal[0]?.name ?? 'Tanpa dataset');
      g.set(nama, [...(g.get(nama) ?? []), i]);
    }
    return [...g.entries()].map(([nama, daftar]) => ({
      nama,
      daftar: daftar.sort((a, b) => urutan(a) - urutan(b) || a.name.localeCompare(b.name, 'id')),
    }));
  });

  /** Urutan tampil: persentase, jumlah, rata-rata, lainnya. */
  function urutan(i: Indicator): number {
    if (i.name.startsWith('Persentase')) return 0;
    if (i.name.startsWith('Jumlah')) return 1;
    if (i.name.startsWith('Rata-rata')) return 2;
    return 3;
  }

  const sel = $derived(indicators.find(i => i.id === pilih) ?? null);
  const datasetSel = $derived(sel ? datasetDari(sel).map(d => d.name).join(' dan ') : '');

  async function pilihIndikator(id: number) {
    pilih = id;
    tersimpan = null;
    simpan_pesan = ''; simpan_galat = ''; hasil_terakhir = null;
    const ind = indicators.find(i => i.id === id);
    if (!ind) return;
    detail = { name: ind.name, definition: ind.definition ?? '', interpretation: ind.interpretation ?? '', unit: ind.unit ?? '' };
    const meta = await api.indicator.metadata(id);
    if (pilih !== id) return;
    ms = { ...MS_KOSONG, ...(meta ?? {}) };
    tersimpan = sidik();
    const semua = await Promise.all(datasetDari(ind).map(d => api.periode.daftar(d.id)));
    const periode = [...new Set(semua.flat().map(p => p.period_value))].sort().reverse();
    // Dataset pembangun bisa berbeda periode terakhirnya: tampilkan periode terbaru yang bernilai.
    let terbaru: { period: string; nilai: number | null; wilayah: string } | null = null;
    for (const p of periode) {
      const hasil = await api.indicator.hasil(id, p);
      const kab = hasil.find(h => h.region_level === 'kabupaten' || h.region_level === 'total');
      const ini = { period: p, nilai: kab?.value_num ?? null, wilayah: kab?.region_name ?? '' };
      terbaru ??= ini;
      if (ini.nilai !== null) { terbaru = ini; break; }
    }
    if (pilih === id) hasil_terakhir = terbaru;
  }

  function uraianVariabel(ind: Indicator): string[] {
    const lintas = datasetDari(ind).length > 1;
    const variabel = ind.variables.map(v => {
      const { v: va, ds } = varInfo(v.variable_id);
      const nama = va ? `“${va.name}”` : `variabel #${v.variable_id}`;
      const cara = v.aggregate === 'count_text'
        ? `${CARA.count_text} ${nama} = “${v.filter_text ?? ''}”`
        : `${CARA[v.aggregate ?? 'sum'] ?? v.aggregate} ${nama}`;
      const geser = v.period_offset ?? 0;
      const kapan = geser === -1 ? ' pada tahun sebelumnya' : geser < -1 ? ` ${-geser} tahun sebelumnya` : '';
      return `${v.alias} = ${cara}${kapan}${lintas && ds ? `, dari dataset ${ds.name}` : ''}`;
    });
    return [...variabel, ...ind.unit_counts.map(h => uraianHitungan(h, hitungan))];
  }

  async function simpanDetail(e: SubmitEvent) {
    e.preventDefault();
    if (!sel) return;
    menyimpan = true; simpan_pesan = ''; simpan_galat = '';
    const dikirim = sidik();
    try {
      await api.indicator.ubah(sel.id, {
        code: sel.code, name: detail.name.trim(), definition: detail.definition || undefined,
        interpretation: detail.interpretation || undefined, unit: detail.unit || undefined,
        formula: sel.formula, aggregation_rule: sel.aggregation_rule, variables: sel.variables,
        unit_counts: sel.unit_counts,
      }, null);
      const kosongJadiNull = (t: string | null) => (t && t.trim() ? t.trim() : null);
      await api.indicator.simpanMetadata(sel.id, {
        ...ms,
        concept: kosongJadiNull(ms.concept), method_text: kosongJadiNull(ms.method_text),
        measure: ms.measure || null,
        presentation_classification: kosongJadiNull(ms.presentation_classification),
        builder_indicators: kosongJadiNull(ms.builder_indicators),
        producing_activity: kosongJadiNull(ms.producing_activity),
        estimation_level: kosongJadiNull(ms.estimation_level), legal_basis: kosongJadiNull(ms.legal_basis),
      });
      tersimpan = dikirim;
      indicators = await api.indicator.daftar();
      simpan_pesan = 'Perubahan tersimpan.';
    } catch (err) { simpan_galat = String(err); }
    finally { menyimpan = false; }
  }

  function buka_form(ind?: Indicator) {
    form_error = '';
    if (ind) {
      edit_id = ind.id;
      form = {
        code: ind.code, name: ind.name,
        definition: ind.definition ?? '', interpretation: ind.interpretation ?? '',
        unit: ind.unit ?? '', formula: ind.formula,
        aggregation_rule: ind.aggregation_rule,
      };
      sumber = barisSumber(ind, id => varInfo(id).ds?.id ?? 0);
    } else {
      edit_id = null;
      form = { ...FORM_KOSONG };
      sumber = [sumberDari(`dataset:${datasets[0]?.id ?? 0}`)];
    }
    tampil_form = true;
  }

  function tambah_sumber(asal: string) {
    const baru = sumberDari(asal);
    sumber = [...sumber, baru.jenis === 'acuan' ? pilihHitungan(baru, hitunganPertama(hitungan, baru.asal_id), sumber) : baru];
  }

  function ganti_asal(i: number, asal: string) {
    const baru = { ...sumberDari(asal), alias: sumber[i].alias_otomatis ? '' : sumber[i].alias,
                   alias_otomatis: sumber[i].alias_otomatis };
    sumber[i] = baru.jenis === 'acuan'
      ? pilihHitungan(baru, hitunganPertama(hitungan, baru.asal_id), sumber.filter((_, x) => x !== i)) : baru;
  }

  function hapus_sumber(i: number) {
    sumber = sumber.filter((_, idx) => idx !== i);
  }

  async function simpan() {
    if (!form.code.trim() || !form.name.trim() || !form.formula.trim()) {
      form_error = 'Kode, nama, dan formula wajib diisi.'; return;
    }
    const masalah = periksaSumber(sumber);
    if (masalah) { form_error = masalah; return; }
    form_loading = true; form_error = '';
    const input: IndicatorInput = {
      code: form.code.trim(), name: form.name.trim(),
      definition: form.definition || undefined,
      interpretation: form.interpretation || undefined,
      unit: form.unit || undefined, formula: form.formula.trim(),
      aggregation_rule: form.aggregation_rule, ...keSumber(sumber),
    };
    try {
      if (edit_id) {
        const d = await api.indicator.dampak(edit_id, input);
        if (d.metode_berubah) { menunggu = { id: edit_id, input }; dampak = d; return; }
        await api.indicator.ubah(edit_id, input, null);
      }
      const id = edit_id ?? await api.indicator.buat(input);
      tampil_form = false; await muat(); await pilihIndikator(id);
    } catch (e) { form_error = String(e); }
    finally { form_loading = false; }
  }

  // Cara hitung berubah: tunjukkan akibatnya dan minta alasan sebelum disimpan.
  let dampak = $state<DampakIndikator | null>(null);
  let menunggu = $state<{ id: number; input: IndicatorInput } | null>(null);
  async function simpanCaraHitung(alasan: string) {
    if (!menunggu) return;
    await api.indicator.ubah(menunggu.id, menunggu.input, alasan);
    tampil_form = false; await muat(); if (pilih) await pilihIndikator(pilih);
  }

  let dlg_arsip = $state(false);
  let pesan_arsip = $state('');
  async function buka_arsip() {
    if (!sel) return;
    simpan_galat = '';
    try {
      pesan_arsip = pesanArsip('indikator', sel.name, await api.indicator.dampakArsip(sel.id));
      dlg_arsip = true;
    } catch (e) { simpan_galat = String(e); }
  }
  async function arsipkan() {
    if (!sel) return;
    await api.indicator.arsipkan(sel.id);
    await muat();
  }
  async function pulihkan(i: ItemArsip) {
    await api.indicator.pulihkan(i.id);
    await muat();
  }

  onMount(muat);
</script>

<div class="p-6 max-w-[1280px]">
  <div class="flex flex-wrap items-end justify-between gap-4 mb-5">
    <div>
      <h1 class="text-xl font-semibold">Indikator</h1>
      <p class="text-sm mt-1" style="color:var(--muted)">
        Kelola definisi dan MS-Ind. Hasilnya dihitung otomatis setiap impor dan tampil di Beranda.
      </p>
    </div>
    <div class="flex gap-2">
      <ImporIsian lembar={['Indikator']} onselesai={muat} />
      <Button varian="utama" onclick={() => tanyaDulu(() => buka_form())}>+ Indikator baru</Button>
    </div>
  </div>

  {#if error}
    <p class="text-sm text-red-700 mb-3" role="alert">{error}</p>
  {:else if loading && indicators.length === 0}
    <p class="text-sm" style="color:var(--muted)">Memuat…</p>
  {:else if indicators.length === 0}
    <div class="rounded-lg border p-10 text-center" style="border-color:var(--border)">
      <p class="font-medium mb-1">Belum ada indikator</p>
      <p class="text-sm" style="color:var(--muted)">Buat indikator untuk menghitung nilai dari variabel dataset.</p>
    </div>
    <DaftarArsip judul="Indikator yang diarsipkan" daftar={arsip} onpulihkan={pulihkan} />
  {:else}
    <div class="flex flex-wrap gap-5 items-start">
      <section aria-label="Daftar indikator" class="w-full md:w-[340px] shrink-0 rounded-lg border bg-white p-3" style="border-color:var(--border)">
        <label class="block">
          <span class="sr-only">Cari indikator</span>
          <input type="search" bind:value={cari} placeholder="Cari indikator"
            class="w-full border rounded-md px-3 py-2 text-sm" style="border-color:var(--border)" />
        </label>
        {#each kelompok as g (g.nama)}
          <div class="flex justify-between items-center mt-4 mb-1 px-1">
            <h2 class="text-sm font-semibold">{g.nama}</h2>
            <span class="text-xs" style="color:var(--muted)">{g.daftar.length} indikator</span>
          </div>
          <ul>
            {#each g.daftar as i (i.id)}
              <li>
                <button type="button" onclick={() => tanyaDulu(() => pilihIndikator(i.id))} aria-current={i.id === pilih ? 'true' : undefined}
                  class="w-full text-left rounded-md px-2 py-1.5 text-sm {i.id === pilih ? 'bg-blue-50 text-blue-700 font-medium' : 'hover:bg-gray-50 text-gray-700'}">
                  {i.name}
                </button>
              </li>
            {/each}
          </ul>
        {/each}
        <DaftarArsip judul="Diarsipkan" daftar={arsip} onpulihkan={pulihkan} />
      </section>

      {#if sel}
        <form onsubmit={simpanDetail} aria-label="Detail indikator" class="flex-1 min-w-[320px] rounded-lg border bg-white p-5 flex flex-col gap-5" style="border-color:var(--border)">
          <div class="flex flex-wrap justify-between gap-4 items-start">
            <div class="min-w-0">
              <div class="text-xs" style="color:var(--muted)">{datasetSel || 'Tanpa dataset'} · versi metode {sel.method_version}</div>
              <h2 class="text-lg font-semibold mt-0.5">{sel.name}</h2>
              <div class="flex flex-wrap gap-1.5 mt-2 text-xs">
                <span class="px-2 py-0.5 rounded-full bg-gray-100">Dihitung otomatis</span>
                {#if sel.unit}<span class="px-2 py-0.5 rounded-full bg-gray-100">Satuan: {sel.unit}</span>{/if}
                {#if ms.legal_basis?.toLowerCase().includes('rpjmd')}
                  <span class="px-2 py-0.5 rounded-full border" style="border-color:#c7d2fe;color:#3730a3">Indikator RPJMD</span>
                {/if}
              </div>
            </div>
            <div class="rounded-md border px-4 py-2 min-w-[200px]" style="border-color:var(--border);background:var(--bg)">
              {#if hasil_terakhir}
                <div class="text-xs" style="color:var(--muted)">Hasil terakhir, {hasil_terakhir.wilayah || ''} {hasil_terakhir.period}</div>
                <div class="text-xl font-bold tabular-nums">{formatNilai(hasil_terakhir.nilai, { measure: ms.measure, unit: sel.unit })}</div>
              {:else}
                <div class="text-xs" style="color:var(--muted)">Belum ada hasil</div>
              {/if}
              <a href="/" class="text-xs text-blue-700 hover:underline">Lihat di Beranda</a>
            </div>
          </div>

          <div>
            <h3 class="text-sm font-semibold mb-2">Cara hitung</h3>
            <div class="rounded-md px-4 py-3 text-sm" style="background:#eff6ff;border:1px solid #bfdbfe">
              {ms.method_text ?? sel.formula}
            </div>
            <ul class="text-xs mt-2 flex flex-col gap-0.5" style="color:var(--muted)">
              <li>Rumus: <code>{sel.formula}</code></li>
              {#each uraianVariabel(sel) as u (u)}<li>{u}</li>{/each}
              <li>Nilai kosong tidak dihitung sebagai nol.</li>
            </ul>
            <button type="button" class="text-xs text-blue-700 hover:underline mt-1" onclick={() => tanyaDulu(() => buka_form(sel))}>Ubah cara hitung</button>
          </div>

          <div class="grid grid-cols-1 md:grid-cols-2 gap-4 text-sm">
            <h3 class="md:col-span-2 text-sm font-semibold -mb-2">Definisi dan metadata (MS-Ind)</h3>
            <label class="md:col-span-2 flex flex-col gap-1"><span class="text-xs font-medium">Nama indikator</span>
              <input bind:value={detail.name} required class="border rounded px-2 py-1.5" style="border-color:var(--border)" /></label>
            <label class="md:col-span-2 flex flex-col gap-1"><span class="text-xs font-medium">Konsep</span>
              <textarea rows="3" bind:value={ms.concept} class="border rounded px-2 py-1.5" style="border-color:var(--border)"></textarea></label>
            <label class="md:col-span-2 flex flex-col gap-1"><span class="text-xs font-medium">Definisi</span>
              <textarea rows="2" bind:value={detail.definition} class="border rounded px-2 py-1.5" style="border-color:var(--border)"></textarea></label>
            <label class="md:col-span-2 flex flex-col gap-1"><span class="text-xs font-medium">Interpretasi</span>
              <textarea rows="2" bind:value={detail.interpretation} class="border rounded px-2 py-1.5" style="border-color:var(--border)"></textarea></label>
            <label class="md:col-span-2 flex flex-col gap-1"><span class="text-xs font-medium">Metode penghitungan (kalimat)</span>
              <textarea rows="2" bind:value={ms.method_text} class="border rounded px-2 py-1.5" style="border-color:var(--border)"></textarea></label>
            <label class="flex flex-col gap-1"><span class="text-xs font-medium">Ukuran</span>
              <select bind:value={ms.measure} class="border rounded px-2 py-1.5" style="border-color:var(--border)">
                <option value={null}>— pilih —</option>
                {#each ukuran as u (u.code)}<option value={u.code}>{u.name}</option>{/each}
              </select></label>
            <label class="flex flex-col gap-1"><span class="text-xs font-medium">Satuan</span>
              <input bind:value={detail.unit} class="border rounded px-2 py-1.5" style="border-color:var(--border)" /></label>
            <label class="flex flex-col gap-1"><span class="text-xs font-medium">Klasifikasi penyajian</span>
              <input bind:value={ms.presentation_classification} placeholder="mis. Kabupaten, kecamatan; tahunan" class="border rounded px-2 py-1.5" style="border-color:var(--border)" /></label>
            <label class="flex flex-col gap-1"><span class="text-xs font-medium">Level estimasi</span>
              <input bind:value={ms.estimation_level} class="border rounded px-2 py-1.5" style="border-color:var(--border)" /></label>
            <label class="md:col-span-2 flex flex-col gap-1"><span class="text-xs font-medium">Kegiatan penghasil</span>
              <input bind:value={ms.producing_activity} class="border rounded px-2 py-1.5" style="border-color:var(--border)" /></label>
            <label class="md:col-span-2 flex flex-col gap-1"><span class="text-xs font-medium">Dasar hukum (tulis “RPJMD” bila indikator RPJMD)</span>
              <input bind:value={ms.legal_basis} class="border rounded px-2 py-1.5" style="border-color:var(--border)" /></label>
            <label class="flex items-center gap-2"><input type="checkbox" bind:checked={ms.is_composite} /> Indikator komposit</label>
            {#if ms.is_composite}
              <label class="flex flex-col gap-1"><span class="text-xs font-medium">Indikator pembangun</span>
                <input bind:value={ms.builder_indicators} class="border rounded px-2 py-1.5" style="border-color:var(--border)" /></label>
            {/if}
            <label class="flex items-center gap-2 md:col-span-2"><input type="checkbox" bind:checked={ms.is_public} /> Boleh dipublikasikan (dapat diakses umum)</label>
          </div>

          <div class="flex items-center justify-end gap-3 border-t pt-4" style="border-color:var(--border)">
            <div class="mr-auto"><Button onclick={() => tanyaDulu(buka_arsip)}>Arsipkan indikator</Button></div>
            {#if simpan_pesan}<span class="text-sm" style="color:var(--success)" role="status">{simpan_pesan}</span>{/if}
            {#if simpan_galat}<span class="text-sm text-red-700" role="alert">{simpan_galat}</span>{/if}
            <Button onclick={() => pilih && pilihIndikator(pilih)}>Batalkan</Button>
            <Button varian="utama" type="submit" disabled={menyimpan}>{menyimpan ? 'Menyimpan…' : 'Simpan perubahan'}</Button>
          </div>
        </form>
      {/if}
    </div>
  {/if}
</div>

<ConfirmDialog
  bind:terbuka={dlg_arsip}
  judul="Arsipkan indikator?"
  pesan={pesan_arsip}
  labelKonfirmasi="Arsipkan"
  onkonfirmasi={arsipkan}
/>

<!-- Modal Form Indikator -->
{#if tampil_form}
  <div class="fixed inset-0 bg-black/40 flex items-center justify-center z-50">
    <div class="bg-white rounded-xl shadow-xl w-full max-w-2xl mx-4 p-6 overflow-y-auto max-h-[90vh]">
      <h2 class="text-base font-semibold mb-4">
        {edit_id ? 'Ubah Indikator' : 'Indikator Baru'}
      </h2>
      {#if form_error}
        <p class="text-sm text-red-600 mb-3">{form_error}</p>
      {/if}
      <div class="space-y-3">
        <div class="grid grid-cols-2 gap-3">
          <label class="block">
            <span class="text-xs font-medium text-gray-600">Kode *</span>
            <input bind:value={form.code} class="mt-1 w-full border rounded px-2 py-1.5 text-sm font-mono"
              style="border-color:var(--border)" placeholder="pkk_binaan_persen" />
          </label>
          <label class="block">
            <span class="text-xs font-medium text-gray-600">Satuan</span>
            <input bind:value={form.unit} class="mt-1 w-full border rounded px-2 py-1.5 text-sm"
              style="border-color:var(--border)" placeholder="persen" />
          </label>
        </div>
        <label class="block">
          <span class="text-xs font-medium text-gray-600">Nama *</span>
          <input bind:value={form.name} class="mt-1 w-full border rounded px-2 py-1.5 text-sm"
            style="border-color:var(--border)" />
        </label>
        <label class="block">
          <span class="text-xs font-medium text-gray-600">Formula *</span>
          <input bind:value={form.formula} class="mt-1 w-full border rounded px-2 py-1.5 text-sm font-mono"
            style="border-color:var(--border)" placeholder="ratio(binaan, kelompok) * 100" />
          <p class="text-xs mt-1" style="color:var(--muted)">Fungsi: sum, avg, count, ratio, if. Pakai alias dari daftar di bawah.</p>
        </label>
        <label class="block">
          <span class="text-xs font-medium text-gray-600">Definisi</span>
          <textarea bind:value={form.definition} rows="2"
            class="mt-1 w-full border rounded px-2 py-1.5 text-sm" style="border-color:var(--border)"></textarea>
        </label>
        <div>
          <div class="text-xs font-medium text-gray-600">Bilangan dalam formula *</div>
          <p class="text-xs mb-2" style="color:var(--muted)">
            Setiap bilangan boleh dari dataset yang berbeda. Jumlah desa, sekolah, atau OPD bisa dihitung langsung dari daftar acuannya.
          </p>
          {#each sumber as v, i (i)}
            <div class="rounded-md border p-2 mb-2 text-xs flex flex-col gap-2" style="border-color:var(--border)">
              <div class="flex gap-2 items-end">
                <label class="flex-1 min-w-0">
                  <span class="text-gray-600">Diambil dari</span>
                  <select value={`${v.jenis}:${v.asal_id}`} onchange={e => ganti_asal(i, e.currentTarget.value)}
                    class="mt-0.5 w-full border rounded px-2 py-1" style="border-color:var(--border)">
                    {#if v.jenis === 'dataset' && !datasets.some(d => d.id === v.asal_id)}
                      <option value={`dataset:${v.asal_id}`}>— pilih dataset —</option>
                    {/if}
                    <optgroup label="Dataset">
                      {#each datasets as d (d.id)}<option value={`dataset:${d.id}`}>{d.name}</option>{/each}
                    </optgroup>
                    <optgroup label="Jumlah baris daftar acuan">
                      {#each daftarAcuan as [id, nama] (id)}<option value={`acuan:${id}`}>{nama}</option>{/each}
                    </optgroup>
                  </select>
                </label>
                <label class="w-44">
                  <span class="text-gray-600">Alias dalam formula</span>
                  <input bind:value={v.alias} oninput={() => (v.alias_otomatis = false)} placeholder="alias"
                    class="mt-0.5 w-full border rounded px-2 py-1 font-mono" style="border-color:var(--border)" />
                </label>
                <button type="button" onclick={() => hapus_sumber(i)} aria-label="Hapus bilangan {v.alias}"
                  class="text-red-600 px-1 py-1">✕</button>
              </div>
              {#if v.jenis === 'acuan'}
                <label>
                  <span class="text-gray-600">Yang dihitung</span>
                  <select value={v.unit_kind} class="mt-0.5 w-full border rounded px-2 py-1" style="border-color:var(--border)"
                    onchange={e => (sumber[i] = pilihHitungan(v, hitungan.find(h => h.list_id === v.asal_id && h.unit_kind === e.currentTarget.value), sumber.filter((_, x) => x !== i)))}>
                    {#each hitungan.filter(h => h.list_id === v.asal_id) as h (h.unit_kind)}
                      <option value={h.unit_kind}>{h.label} ({h.jumlah})</option>
                    {/each}
                  </select>
                </label>
                <p style="color:var(--muted)">
                  Dihitung otomatis untuk tiap wilayah atau kelompok. Semua baris yang masih berlaku ikut dihitung, termasuk yang belum mengirim data.
                </p>
              {:else}
                <label>
                  <span class="text-gray-600">Variabel</span>
                  <select value={v.variable_id} class="mt-0.5 w-full border rounded px-2 py-1" style="border-color:var(--border)"
                    onchange={e => (sumber[i] = pilihVariabel(v, variables[v.asal_id]?.find(x => x.id === Number(e.currentTarget.value)), sumber.filter((_, x) => x !== i)))}>
                    <option value={0}>— pilih variabel —</option>
                    {#each variables[v.asal_id] ?? [] as va (va.id)}
                      <option value={va.id}>{va.name} ({va.code})</option>
                    {/each}
                  </select>
                </label>
                <div class="flex flex-wrap gap-2 items-center">
                  <select bind:value={v.aggregate} aria-label="Cara hitung"
                    class="border rounded px-2 py-1" style="border-color:var(--border)">
                    <option value="sum">Jumlahkan nilai</option>
                    <option value="count">Hitung baris yang berisi</option>
                    <option value="count_text">Hitung baris dengan teks…</option>
                  </select>
                  {#if v.aggregate === 'count_text'}
                    <input bind:value={v.filter_text} placeholder="mis. Mandiri" aria-label="Teks yang dihitung"
                      class="w-28 border rounded px-2 py-1" style="border-color:var(--border)" />
                  {/if}
                  <select bind:value={v.period_offset} aria-label="Periode data"
                    class="border rounded px-2 py-1" style="border-color:var(--border)">
                    <option value={0}>periode ini</option>
                    <option value={-1}>tahun sebelumnya</option>
                  </select>
                </div>
              {/if}
            </div>
          {/each}
          <div class="flex flex-wrap gap-4 mt-1">
            <button type="button" onclick={() => tambah_sumber(`dataset:${sumber.findLast(s => s.jenis === 'dataset')?.asal_id ?? datasets[0]?.id ?? 0}`)}
              class="text-xs text-blue-600 hover:underline">+ Variabel dataset</button>
            {#if daftarAcuan.length > 0}
              <button type="button" onclick={() => tambah_sumber(`acuan:${daftarAcuan[0][0]}`)}
                class="text-xs text-blue-600 hover:underline">+ Jumlah baris daftar acuan</button>
            {/if}
          </div>
        </div>
      </div>
      <div class="flex justify-end gap-2 mt-5">
        <button onclick={() => tampil_form = false}
          class="px-3 py-1.5 text-sm border rounded-md" style="border-color:var(--border)">Batal</button>
        <button onclick={simpan} disabled={form_loading}
          class="px-3 py-1.5 text-sm rounded-md text-white" style="background:var(--primary)">
          {form_loading ? 'Menyimpan...' : 'Simpan'}
        </button>
      </div>
    </div>
  </div>
{/if}

<DialogDampak bind:dampak measure={edit_id === pilih ? ms.measure ?? null : null} unit={form.unit || null} onsimpan={simpanCaraHitung} />
