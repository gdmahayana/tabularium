<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Indikator: kelola definisi dan MS-Ind. Hasil dihitung otomatis dan tampil di Beranda. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type Indicator, type IndicatorInput, type IndicatorMetadata, type Variable,
           type Dataset, type PilihanMetadata } from '#lib/api';
  import { page } from '$app/state';
  import Button from '#lib/ui/Button.svelte';
  import { formatNilai } from '#lib/format-dasbor';

  let indicators = $state<Indicator[]>([]);
  let datasets   = $state<Dataset[]>([]);
  let variables  = $state<Record<number, Variable[]>>({});
  let loading    = $state(true);
  let error      = $state('');
  let cari       = $state('');
  let pilih      = $state<number | null>(null);

  let tampil_form  = $state(false);
  let edit_id      = $state<number | null>(null);
  let form_loading = $state(false);
  let form_error   = $state('');

  let form = $state<IndicatorInput & { dataset_id: number }>({
    dataset_id: 0, code: '', name: '', definition: '', interpretation: '',
    unit: '', formula: '', aggregation_rule: 'sum', variables: [],
  });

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

  let ukuran = $state<PilihanMetadata[]>([]);
  const CARA: Record<string, string> = {
    sum: 'jumlah nilai', count: 'banyaknya baris yang berisi', count_text: 'banyaknya baris dengan isian',
  };

  async function muat() {
    loading = true; error = '';
    try {
      [indicators, datasets, ukuran] = await Promise.all([
        api.indicator.daftar(), api.dataset.daftar(),
        api.metadata.pilihan().then(p => p.filter(x => x.kind === 'ukuran')),
      ]);
      for (const d of datasets) variables[d.id] = await api.variable.daftar(d.id);
      if (pilih === null || !indicators.some(i => i.id === pilih)) {
        const minta = Number(page.url.searchParams.get('indikator'));
        const awal = indicators.find(i => i.id === minta) ?? indicators.find(i => i.code === 'indeks_desa_persen_mandiri') ?? indicators[0];
        if (awal) await pilihIndikator(awal.id);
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

  const kelompok = $derived.by(() => {
    const q = cari.trim().toLowerCase();
    const g = new Map<string, Indicator[]>();
    for (const i of indicators) {
      if (q && !i.name.toLowerCase().includes(q)) continue;
      const nama = varInfo(i.variables[0]?.variable_id ?? -1).ds?.name ?? 'Tanpa dataset';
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
  const datasetSel = $derived(sel ? varInfo(sel.variables[0]?.variable_id ?? -1).ds : undefined);

  async function pilihIndikator(id: number) {
    pilih = id;
    simpan_pesan = ''; simpan_galat = ''; hasil_terakhir = null;
    const ind = indicators.find(i => i.id === id);
    if (!ind) return;
    detail = { name: ind.name, definition: ind.definition ?? '', interpretation: ind.interpretation ?? '', unit: ind.unit ?? '' };
    ms = { ...MS_KOSONG, ...((await api.indicator.metadata(id)) ?? {}) };
    const ds = varInfo(ind.variables[0]?.variable_id ?? -1).ds;
    if (ds) {
      const periode = await api.periode.daftar(ds.id);
      const p = periode[0]?.period_value;
      if (p) {
        const hasil = await api.indicator.hasil(id, p);
        const kab = hasil.find(h => h.region_level === 'kabupaten' || h.region_level === 'total');
        hasil_terakhir = { period: p, nilai: kab?.value_num ?? null, wilayah: kab?.region_name ?? '' };
      }
    }
  }

  function uraianVariabel(ind: Indicator): string[] {
    return ind.variables.map(v => {
      const { v: va } = varInfo(v.variable_id);
      const nama = va ? `“${va.name}”` : `variabel #${v.variable_id}`;
      const cara = v.aggregate === 'count_text'
        ? `${CARA.count_text} ${nama} = “${v.filter_text ?? ''}”`
        : `${CARA[v.aggregate ?? 'sum'] ?? v.aggregate} ${nama}`;
      const geser = v.period_offset ?? 0;
      const kapan = geser === -1 ? ' pada tahun sebelumnya' : geser < -1 ? ` ${-geser} tahun sebelumnya` : '';
      return `${v.alias} = ${cara}${kapan}`;
    });
  }

  async function simpanDetail(e: SubmitEvent) {
    e.preventDefault();
    if (!sel) return;
    menyimpan = true; simpan_pesan = ''; simpan_galat = '';
    try {
      await api.indicator.ubah(sel.id, {
        code: sel.code, name: detail.name.trim(), definition: detail.definition || undefined,
        interpretation: detail.interpretation || undefined, unit: detail.unit || undefined,
        formula: sel.formula, aggregation_rule: sel.aggregation_rule, variables: sel.variables,
      });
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
      indicators = await api.indicator.daftar();
      simpan_pesan = 'Perubahan tersimpan.';
    } catch (err) { simpan_galat = String(err); }
    finally { menyimpan = false; }
  }

  function buka_form(ind?: Indicator) {
    form_error = '';
    if (ind) {
      edit_id = ind.id;
      const var0 = ind.variables[0];
      const ds_id = var0 ? Object.entries(variables).find(([,vs]) =>
        vs.some(v => v.id === var0.variable_id))?.[0] : '0';
      form = {
        dataset_id: Number(ds_id ?? 0), code: ind.code, name: ind.name,
        definition: ind.definition ?? '', interpretation: ind.interpretation ?? '',
        unit: ind.unit ?? '', formula: ind.formula,
        aggregation_rule: ind.aggregation_rule,
        variables: ind.variables.map(v => ({ ...v })),
      };
    } else {
      edit_id = null;
      form = { dataset_id: datasets[0]?.id ?? 0, code: '', name: '',
               definition: '', interpretation: '', unit: '', formula: '',
               aggregation_rule: 'sum', variables: [] };
    }
    tampil_form = true;
  }

  function tambah_var() {
    form.variables = [
      ...form.variables,
      { variable_id: 0, alias: '', aggregate: 'sum', filter_text: null, period_offset: 0 }
    ];
  }

  function hapus_var(i: number) {
    form.variables = form.variables.filter((_, idx) => idx !== i);
  }

  async function simpan() {
    if (!form.code.trim() || !form.name.trim() || !form.formula.trim()) {
      form_error = 'Kode, nama, dan formula wajib diisi.'; return;
    }
    if (form.variables.some(v => !v.alias.trim() || !v.variable_id)) {
      form_error = 'Semua variabel harus memiliki alias dan variabel terpilih.'; return;
    }
    form_loading = true; form_error = '';
    const input: IndicatorInput = {
      code: form.code.trim(), name: form.name.trim(),
      definition: form.definition || undefined,
      interpretation: form.interpretation || undefined,
      unit: form.unit || undefined, formula: form.formula.trim(),
      aggregation_rule: form.aggregation_rule, variables: form.variables,
    };
    try {
      if (edit_id) await api.indicator.ubah(edit_id, input);
      else await api.indicator.buat(input);
      tampil_form = false; await muat(); if (pilih) await pilihIndikator(pilih);
    } catch (e) { form_error = String(e); }
    finally { form_loading = false; }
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
    <Button varian="utama" onclick={() => buka_form()}>+ Indikator baru</Button>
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
                <button type="button" onclick={() => pilihIndikator(i.id)} aria-current={i.id === pilih ? 'true' : undefined}
                  class="w-full text-left rounded-md px-2 py-1.5 text-sm {i.id === pilih ? 'bg-blue-50 text-blue-700 font-medium' : 'hover:bg-gray-50 text-gray-700'}">
                  {i.name}
                </button>
              </li>
            {/each}
          </ul>
        {/each}
      </section>

      {#if sel}
        <form onsubmit={simpanDetail} aria-label="Detail indikator" class="flex-1 min-w-[320px] rounded-lg border bg-white p-5 flex flex-col gap-5" style="border-color:var(--border)">
          <div class="flex flex-wrap justify-between gap-4 items-start">
            <div class="min-w-0">
              <div class="text-xs" style="color:var(--muted)">{datasetSel?.name ?? 'Tanpa dataset'} · versi metode {sel.method_version}</div>
              <h2 class="text-lg font-semibold mt-0.5">{sel.name}</h2>
              <div class="flex flex-wrap gap-1.5 mt-2 text-xs">
                <span class="px-2 py-0.5 rounded-full bg-gray-100">Dihitung otomatis setiap impor</span>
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
            <button type="button" class="text-xs text-blue-700 hover:underline mt-1" onclick={() => buka_form(sel)}>Ubah cara hitung</button>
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
          <p class="text-xs mt-1" style="color:var(--muted)">Fungsi: sum, avg, count, ratio, if. Pakai alias variabel di bawah.</p>
        </label>
        <label class="block">
          <span class="text-xs font-medium text-gray-600">Definisi</span>
          <textarea bind:value={form.definition} rows="2"
            class="mt-1 w-full border rounded px-2 py-1.5 text-sm" style="border-color:var(--border)"></textarea>
        </label>
        <div>
          <div class="flex items-center justify-between mb-1">
            <span class="text-xs font-medium text-gray-600">Dataset sumber</span>
            <select bind:value={form.dataset_id}
              class="border rounded px-2 py-1 text-xs" style="border-color:var(--border)">
              {#each datasets as d}<option value={d.id}>{d.name}</option>{/each}
            </select>
          </div>
          <div class="text-xs font-medium text-gray-600 mb-1">Variabel → Alias dalam formula</div>
          {#each form.variables as v, i}
            <div class="flex gap-2 mb-1 items-center">
              <select bind:value={v.variable_id}
                class="flex-1 border rounded px-2 py-1 text-xs" style="border-color:var(--border)">
                <option value={0}>— pilih variabel —</option>
                {#each variables[form.dataset_id] ?? [] as va}
                  <option value={va.id}>{va.name} ({va.code})</option>
                {/each}
              </select>
              <span class="text-xs text-gray-400">→</span>
              <input bind:value={v.alias} placeholder="alias"
                class="w-28 border rounded px-2 py-1 text-xs font-mono" style="border-color:var(--border)" />
              <button onclick={() => hapus_var(i)} class="text-red-400 text-xs">✕</button>
            </div>
            <div class="flex gap-2 mb-2 ml-1 items-center text-xs">
              <select bind:value={v.aggregate} aria-label="Cara hitung"
                class="border rounded px-2 py-1 text-xs" style="border-color:var(--border)">
                <option value="sum">Jumlahkan nilai</option>
                <option value="count">Hitung baris yang berisi</option>
                <option value="count_text">Hitung baris dengan teks…</option>
              </select>
              {#if v.aggregate === 'count_text'}
                <input bind:value={v.filter_text} placeholder="mis. Mandiri" aria-label="Teks yang dihitung"
                  class="w-28 border rounded px-2 py-1 text-xs" style="border-color:var(--border)" />
              {/if}
              <select bind:value={v.period_offset} aria-label="Periode data"
                class="border rounded px-2 py-1 text-xs" style="border-color:var(--border)">
                <option value={0}>periode ini</option>
                <option value={-1}>tahun sebelumnya</option>
              </select>
            </div>
          {/each}
          <button onclick={tambah_var} class="text-xs text-blue-600 hover:underline mt-1">+ Tambah variabel</button>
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