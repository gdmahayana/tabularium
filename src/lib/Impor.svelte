<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { api } from "#lib/api";
  import type { Dataset, HasilKomit, InfoSheet, Variable } from "#lib/api";
  import { bagiPeriode, namaBaris, pesanBerkas, petakanOtomatis, urutLembar, type BarisBerkas } from "#lib/impor-bantu";
  import { periksaPeriode, contohPeriode } from "#lib/periode";
  import { tampilNilai, tautanKualitas, type Perubahan } from "#lib/format-kualitas";
  import { namaDariJalur } from "#lib/format";
  import { namaBerkas } from "#lib/format-dasbor";
  import { page } from "$app/state";
  import ImporBaris from "#lib/baris/ImporBaris.svelte";
  import DialogPerbaikan from "#lib/kualitas/DialogPerbaikan.svelte";

  // --- State wizard ---
  type Langkah = "pilih_file" | "baris" | "petakan" | "validasi" | "konfirmasi" | "selesai";
  let langkah = $state<Langkah>("pilih_file");

  let filePath = $state("");
  let sheetList = $state<string[]>([]);
  let sheetPilih = $state("");
  let infoFile = $state<Record<string, InfoSheet>>({});
  let preview = $state<Record<string,unknown>[]>([]);
  let kolomFile = $state<string[]>([]);

  let datasets = $state<Dataset[]>([]);
  let datasetId = $state(0);
  let periodValue = $state("");
  let variables = $state<Variable[]>([]);
  let pemetaan = $state<Record<string,number>>({}); // kolom file -> variable_id
  let kolomWilayah = $state(""); // kolom nama baris; tidak dipakai dataset tanpa acuan
  let kolomPeriode = $state(""); // kosong = semua baris untuk periodValue

  /** Satu sesi impor per periode; berkas dengan kolom periode bisa berisi beberapa. */
  let sesi = $state<{ id: number; periode: string; rows: BarisBerkas[] }[]>([]);
  let namaBaru = $state<string[]>([]);
  let batchIds = $state<number[]>([]);
  let periodePerbaikan = $state("");
  let perbedaanLain = $state(0);
  let hasilValidasi = $state<{result:string;issues:{severity:string;message:string}[]}>({result:"",issues:[]});
  let hasilKomit = $state<HasilKomit|null>(null);
  let loading = $state(false);
  let error = $state("");
  let konfirmasiUndo = $state(false);
  let perubahan = $state<Perubahan[]>([]);
  let statusPeriode = $state("draf");
  let dlgPerbaikan = $state(false);
  let pesanPerbaikan = $state("");

  const datasetPilih = $derived(datasets.find(d => d.id === datasetId));
  const tanpaAcuan = $derived(datasetPilih?.list_kind === "tunggal");
  const sebutanBaris = $derived(
    datasetPilih?.list_kind === "umum" ? datasetPilih.list_name
      : datasetPilih?.row_level === "kecamatan" ? "Kecamatan" : "Desa/Kelurahan");
  /** Judul kolom seperti tertulis di berkas, bukan kode dalamnya. */
  const judulKolom = $derived(infoFile[sheetPilih]?.labels ?? {});
  const colMap = $derived(Object.entries(pemetaan).filter(([k, v]) => v > 0 && k !== kolomWilayah && k !== kolomPeriode));

  onMount(async () => {
    try {
      datasets = await api.dataset.daftar();
      const minta = Number(page.url.searchParams.get("dataset"));
      if (datasets.some(d => d.id === minta)) datasetId = tmpl_dataset_id = minta;
    } catch (e) { error = String(e); }
  });

  // --- Langkah 1: pilih file ---
  async function pilihFile() {
    const path = await open({ filters: [{ name: "Excel atau CSV", extensions: ["xlsx","csv"] }] });
    if (!path || typeof path !== "string") return;
    // Isi berkas sebelumnya dibuang dulu supaya tidak dikira milik berkas yang gagal dibaca.
    filePath = ""; infoFile = {}; sheetList = [];
    gantiSheet("");
    loading = true; error = "";
    try {
      infoFile = await api.impor.inspeksiFile(path);
      sheetList = urutLembar(infoFile);
      filePath = path;
      gantiSheet(sheetList[0] ?? "");
    } catch(e) { error = String(e); }
    loading = false;
  }

  // Kolom, pratinjau, dan pemetaan mengikuti sheet yang dipilih.
  function gantiSheet(sheet: string) {
    sheetPilih = sheet;
    kolomFile = infoFile[sheet]?.columns ?? [];
    preview = infoFile[sheet]?.preview ?? [];
    pemetaan = {};
    kolomWilayah = "";
    kolomPeriode = "";
  }

  async function lanjutKePetakan() {
    if (!filePath || !sheetPilih || !datasetId) { error = "Pilih dataset tujuannya dulu."; return; }
    error = "";
    if (datasetPilih?.row_kind === "bebas") { langkah = "baris"; return; }
    try { variables = await api.variable.daftar(datasetId); }
    catch (e) { error = String(e); return; }
    if (!variables.length) { error = "Dataset ini belum punya variabel. Tambahkan dulu di Katalog Data."; return; }
    pemetaan = petakanOtomatis(kolomFile, variables);
    kolomWilayah = !tanpaAcuan && kolomFile.includes("unit_wilayah") ? "unit_wilayah" : "";
    kolomPeriode = datasetPilih?.period_type !== "tanpa_periode"
      ? (kolomFile.find(k => ["period_value", "periode", "tahun"].includes(k)) ?? "") : "";
    langkah = "petakan";
  }

  // --- Langkah 2: petakan kolom ---
  function lanjutKeValidasi() {
    if (!tanpaAcuan && !kolomWilayah) { error = `Pilih kolom yang berisi nama ${sebutanBaris}.`; return; }
    if (!colMap.length) { error = "Petakan minimal satu kolom ke variabel."; return; }
    if (new Set(colMap.map(([, v]) => v)).size < colMap.length) {
      error = "Ada variabel yang dipilih untuk lebih dari satu kolom."; return;
    }
    if (!kolomPeriode) {
      const galatPeriode = periksaPeriode(datasetPilih?.period_type ?? "", periodValue);
      if (galatPeriode) { error = galatPeriode; return; }
    }
    langkah = "validasi";
    jalankanValidasi();
  }

  async function jalankanValidasi() {
    loading = true; error = ""; sesi = []; namaBaru = [];
    hasilValidasi = { result: "gagal", issues: [] };
    try {
      // Baca tabel dari sidecar
      const tabel = await api.impor.bacaTabel(filePath, sheetPilih);
      const semua: BarisBerkas[] = await invoke("cmd_baca_jsonl", { path: tabel.out_path });
      if (!semua.length) throw "Berkas tidak berisi baris data.";
      const { bagian, galat } = kolomPeriode
        ? bagiPeriode(semua, kolomPeriode, datasetPilih?.period_type ?? "", tabel.row_numbers)
        : { bagian: [{ periode: periodValue.trim(), baris: semua, nomor: tabel.row_numbers }], galat: null };
      if (galat) throw galat;
      const nama = [...new Set(semua.map(b => namaBaris(b, kolomWilayah)))];
      const matches = await api.acuan.cocokkan(datasetId, nama);
      namaBaru = datasetPilih?.list_kind === "umum"
        ? matches.filter(m => m.unit_id === null && m.source_name).map(m => m.source_name) : [];
      const tipe = colMap.map(([col, id]) =>
        [col, id, variables.find(x => x.id === id)?.data_type ?? "text"] as [string,number,string]);
      const issues: typeof hasilValidasi.issues = [];
      let result = "lolos";
      for (const { periode, baris, nomor } of bagian) {
        // Nama dirapikan supaya sama dengan yang dicocokkan (spasi di tepi, kode berupa angka).
        const rows = kolomWilayah ? baris.map(b => ({ ...b, [kolomWilayah]: namaBaris(b, kolomWilayah) })) : baris;
        const id = await api.impor.buatSesi(datasetId, filePath.split(/[\\/]/).pop()!, sheetPilih, periode);
        await api.impor.simpanStaging(id, rows);
        await api.impor.simpanUnitMatch(id, matches);
        const h = await api.impor.validasi(id, datasetId, tipe, kolomWilayah, periode);
        issues.push(...h.issues.map((i: { severity: string; message: string }) => ({ ...i, message: pesanBerkas(i.message, nomor, judulKolom) })));
        if (h.result === "gagal" || result === "lolos") result = h.result;
        sesi.push({ id, periode, rows });
      }
      issues.sort((a, b) => Number(b.severity === "fail") - Number(a.severity === "fail"));
      hasilValidasi = { result, issues };
    } catch(e) { error = String(e); langkah = "petakan"; }
    loading = false;
  }

  async function tambahKeDaftar() {
    if (!datasetPilih) return;
    loading = true;
    try {
      await api.acuan.tambahBaris(datasetPilih.list_id, namaBaru);
      await jalankanValidasi();
    } catch(e) { error = String(e); }
    loading = false;
  }

  async function komitImpor() {
    loading = true; error = "";
    batchIds = []; perubahan = []; perbedaanLain = 0; pesanPerbaikan = "";
    const peta = colMap.map(([col, id]) => [col, id, 0] as [string,number,number]);
    const total: HasilKomit = { batch_id: 0, inserted: 0, skipped: 0, berbeda: [] };
    let periode = "";
    try {
      for (const s of sesi) {
        periode = s.periode;
        const h = await api.impor.komit(s.id, datasetId, s.periode, s.rows, peta, kolomWilayah);
        batchIds.push(h.batch_id);
        total.inserted += h.inserted;
        total.skipped += h.skipped;
        // Nilai berkas yang berbeda dari yang tersimpan tidak ditimpa, tetapi ditawarkan sebagai
        // perbaikan, satu periode sekali jalan.
        if (h.berbeda.length && perubahan.length) perbedaanLain += h.berbeda.length;
        else if (h.berbeda.length) {
          periodePerbaikan = s.periode;
          perubahan = h.berbeda.map(b => ({
            unit_name: b.unit_name,
            variable_name: variables.find(v => v.id === b.variable_id)?.name ?? "",
            lama: tampilNilai(b.lama === null ? "kosong" : "terisi", b.lama),
            item: {
              variable_id: b.variable_id, unit_id: b.unit_id, value_status: "terisi",
              value_num: b.value_num, value_text: b.value_text,
            },
          }));
        }
      }
      if (perubahan.length) {
        statusPeriode = (await api.periode.daftar(datasetId))
          .find(p => p.period_value === periodePerbaikan)?.status ?? "draf";
      }
    } catch(e) {
      error = sesi.length > 1 && batchIds.length
        ? `Periode ${periode} belum masuk: ${String(e)} ${batchIds.length} periode sebelumnya sudah tersimpan dan bisa dibatalkan di bawah.`
        : String(e);
    }
    if (batchIds.length) { hasilKomit = total; langkah = "selesai"; }
    loading = false;
  }

  async function undoBatch() {
    if (!hasilKomit) return;
    loading = true; error = "";
    try {
      while (batchIds.length) {
        await api.impor.undoBatch(batchIds[batchIds.length - 1]);
        batchIds.pop();
      }
      langkah = "pilih_file";
      hasilKomit = null;
    } catch (e) {
      error = `Impor belum dibatalkan. ${String(e)} Coba lagi, atau periksa riwayat perubahan dataset.`;
    } finally {
      loading = false;
      konfirmasiUndo = false;
    }
  }
  function imporLain() {
    langkah = "pilih_file";
    filePath = ""; infoFile = {}; sheetList = [];
    gantiSheet("");
    periodValue = ""; sesi = []; batchIds = []; perubahan = [];
    hasilKomit = null; konfirmasiUndo = false; error = ""; pesanPerbaikan = "";
  }

  let tmpl_dataset_id = $state(0);
  let tmpl_period = $state('');
  let tmpl_loading = $state(false);
  let tmpl_pesan = $state('');
  let tmpl_path = $state('');
  let tmpl_galat = $state(false);

  async function unduh_template() {
    if (!tmpl_dataset_id) { tmpl_pesan = 'Pilih dataset dulu.'; return; }
    tmpl_loading = true; tmpl_pesan = ''; tmpl_path = ''; tmpl_galat = false;
    try {
      const nama = datasets.find(d => d.id === tmpl_dataset_id)?.name ?? 'dataset';
      const path = await save({
        defaultPath: `${[namaBerkas(`template ${nama}`), tmpl_period.trim()].filter(Boolean).join('-')}.xlsx`,
        filters: [{ name: 'Excel', extensions: ['xlsx'] }],
      });
      if (!path) return;
      await api.template.generate(tmpl_dataset_id, tmpl_period.trim() || undefined, path);
      tmpl_path = path;
      tmpl_pesan = `Template tersimpan di ${path}`;
    } catch (e) { tmpl_pesan = String(e); tmpl_galat = true; }
    finally { tmpl_loading = false; }
  }

  async function buka_folder_template() {
    try { await api.bukaFolder(tmpl_path); }
    catch (e) { tmpl_pesan = String(e); tmpl_galat = true; }
  }
</script>

<!-- Galat tampil di dekat tombol yang ditekan, supaya terlihat walau halamannya panjang. -->
{#snippet pesanGalat()}
  {#if error}
    <div role="alert" class="p-3 bg-red-50 border border-red-200 rounded text-sm text-red-700">{error}</div>
  {/if}
{/snippet}

<div class="max-w-3xl">

  <!-- Langkah 1: Pilih File -->
  {#if langkah === "pilih_file"}
    <div class="space-y-4">
      <!-- Unduh Template -->
      <div class="rounded-lg border p-4" style="background:var(--surface);border-color:var(--border)">
        <div class="flex items-center gap-2 mb-3">
          <span class="text-sm font-medium">Unduh Template Excel</span>
          <span class="text-xs" style="color:var(--muted)">— isi data sesuai format ini lalu impor kembali</span>
        </div>
        <div class="flex gap-2 items-end flex-wrap">
          <label class="block">
            <span class="text-xs text-gray-600">Dataset</span>
            <select bind:value={tmpl_dataset_id}
              class="mt-1 block border rounded px-2 py-1.5 text-sm" style="border-color:var(--border)">
              <option value={0}>— pilih —</option>
              {#each datasets as d}<option value={d.id}>{d.name}</option>{/each}
            </select>
          </label>
          <label class="block">
            <span class="text-xs text-gray-600">Periode (opsional)</span>
            <input bind:value={tmpl_period} placeholder="mis. 2024"
              class="mt-1 block border rounded px-2 py-1.5 text-sm w-28"
              style="border-color:var(--border)" />
          </label>
          <button onclick={unduh_template} disabled={tmpl_loading || !tmpl_dataset_id}
            class="px-3 py-1.5 text-sm border rounded-md disabled:opacity-50"
            style="border-color:var(--border)">
            {tmpl_loading ? 'Membuat...' : 'Unduh Template'}
          </button>
        </div>
        {#if tmpl_pesan}
          <div class="mt-3 text-sm flex flex-wrap items-center gap-3" role={tmpl_galat ? 'alert' : 'status'}>
            <span class="break-all {tmpl_galat ? 'text-red-700' : 'text-green-700'}">{tmpl_pesan}</span>
            {#if tmpl_path && !tmpl_galat}
              <button onclick={buka_folder_template} class="px-3 py-1.5 text-sm border rounded-md"
                style="border-color:var(--border)">Buka folder</button>
            {/if}
          </div>
        {/if}
      </div>

      <div class="border-t pt-4" style="border-color:var(--border)">
        <p class="text-sm font-medium mb-3">Atau pilih berkas Excel atau CSV yang sudah diisi:</p>
      </div>

      <button onclick={pilihFile}
        class="px-4 py-2 bg-blue-600 text-white rounded hover:bg-blue-700 text-sm">
        Pilih Berkas
      </button>
      {#if filePath}
        <p class="text-sm text-gray-600">File: <span class="font-mono">{namaDariJalur(filePath)}</span></p>
        <div class="flex gap-3 items-end">
          <div>
            <label class="block text-xs text-gray-500 mb-1">Sheet</label>
            <select value={sheetPilih}
              onchange={(e) => gantiSheet((e.target as HTMLSelectElement).value)}
              class="border rounded px-2 py-1 text-sm">
              {#each sheetList as s}<option>{s}</option>{/each}
            </select>
          </div>
          <div>
            <label class="block text-xs text-gray-500 mb-1">Dataset Tujuan</label>
            <select bind:value={datasetId} aria-label="Dataset Tujuan" onchange={() => error = ""}
              aria-invalid={error && !datasetId ? "true" : undefined}
              class="border rounded px-2 py-1 text-sm {error && !datasetId ? 'border-red-500 bg-red-50' : ''}">
              <option value={0}>-- pilih --</option>
              {#each datasets as d}<option value={d.id}>{d.name}</option>{/each}
            </select>
          </div>
        </div>
        {#if preview.length}
          <div class="overflow-x-auto border rounded">
            <table class="text-xs w-full">
              <thead class="bg-gray-50">
                <tr>{#each kolomFile as k}<th class="px-2 py-1 text-left font-medium">{judulKolom[k] ?? k}</th>{/each}</tr>
              </thead>
              <tbody>
                {#each preview as row}
                  <tr class="border-t">
                    {#each kolomFile as k}
                      <td class="px-2 py-1">{row[k] ?? ""}</td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
        {#if datasetPilih?.row_kind !== "bebas" && infoFile[sheetPilih]?.skipped.length}
          <p class="text-xs" style="color:var(--muted)">Dikira baris jumlah atau catatan, jadi tidak ikut dibaca: {infoFile[sheetPilih].skipped.join("; ")}</p>
        {/if}
        {@render pesanGalat()}
        <button onclick={lanjutKePetakan}
          class="px-4 py-2 bg-blue-600 text-white rounded hover:bg-blue-700 text-sm">
          Lanjut →
        </button>
      {:else}
        {@render pesanGalat()}
      {/if}
      {#if loading}<p class="text-sm text-gray-400">Membaca file...</p>{/if}
    </div>

  <!-- Baris bebas punya langkahnya sendiri -->
  {:else if langkah === "baris" && datasetPilih}
    <ImporBaris
      dataset={datasetPilih}
      path={filePath}
      sheet={sheetPilih}
      judul={infoFile[sheetPilih]?.labels ?? {}}
      dilewati={infoFile[sheetPilih]?.skipped ?? []}
      onkembali={() => langkah = "pilih_file"}
    />

  <!-- Langkah 2: Petakan Kolom -->
  {:else if langkah === "petakan"}
    <div class="space-y-4">
      <h2 class="font-semibold text-sm">Petakan Kolom ke Variabel</h2>
      {#if tanpaAcuan}
        <p class="text-sm text-gray-600">Dataset ini tanpa acuan: satu baris berkas berisi nilai untuk satu periode.</p>
      {:else}
        <label class="block text-xs text-gray-500">Kolom nama {sebutanBaris}
          <select bind:value={kolomWilayah} class="mt-1 block border rounded px-2 py-1 text-sm text-black">
            <option value="">-- pilih --</option>
            {#each kolomFile as k}<option value={k}>{judulKolom[k] ?? k}</option>{/each}
          </select>
        </label>
      {/if}
      {#if datasetPilih?.period_type !== "tanpa_periode"}
        <div class="flex gap-3 items-end">
          <label class="block text-xs text-gray-500">Periode
            <select bind:value={kolomPeriode} class="mt-1 block border rounded px-2 py-1 text-sm text-black">
              <option value="">Sama untuk semua baris</option>
              {#each kolomFile as k}<option value={k}>Dari kolom {judulKolom[k] ?? k}</option>{/each}
            </select>
          </label>
          {#if !kolomPeriode}
            <input bind:value={periodValue} aria-label="Periode semua baris" placeholder={contohPeriode(datasetPilih?.period_type ?? "tahunan")} class="border rounded px-2 py-1 text-sm w-28"/>
          {/if}
        </div>
      {/if}
      {#each kolomFile.filter(k => k !== kolomWilayah && k !== kolomPeriode) as kol}
        <div class="flex items-center gap-3">
          <span class="text-sm w-48 truncate" title={judulKolom[kol] ?? kol}>{judulKolom[kol] ?? kol}</span>
          <span class="text-gray-400">→</span>
          <select
            value={pemetaan[kol] ?? 0}
            onchange={(e) => { pemetaan = {...pemetaan, [kol]: Number((e.target as HTMLSelectElement).value)} }}
            class="border rounded px-2 py-1 text-sm">
            <option value={0}>-- abaikan --</option>
            {#each variables as v}<option value={v.id}>{v.name}</option>{/each}
          </select>
        </div>
      {/each}
      {@render pesanGalat()}
      <div class="flex gap-2">
        <button onclick={() => langkah = "pilih_file"} class="px-4 py-2 border rounded text-sm">← Kembali</button>
        <button onclick={lanjutKeValidasi} class="px-4 py-2 bg-blue-600 text-white rounded text-sm">Validasi →</button>
      </div>
    </div>

  <!-- Langkah 3: Validasi -->
  {:else if langkah === "validasi"}
    <div class="space-y-4">
      {#if loading}
        <p class="text-sm text-gray-400">Memvalidasi data...</p>
      {:else}
        <div class="flex items-center gap-2">
          <span class="font-semibold text-sm">Hasil Validasi:</span>
          <span class="px-2 py-0.5 rounded text-xs font-medium
            {hasilValidasi.result === "lolos" ? "bg-green-100 text-green-700" :
             hasilValidasi.result === "peringatan" ? "bg-yellow-100 text-yellow-700" :
             "bg-red-100 text-red-700"}">
            {hasilValidasi.result.toUpperCase()}
          </span>
        </div>
        {#if hasilValidasi.issues.length}
          <div class="space-y-1 max-h-64 overflow-y-auto">
            {#each hasilValidasi.issues as isu}
              <div class="text-xs p-2 rounded
                {isu.severity === "fail" ? "bg-red-50 text-red-700" : "bg-yellow-50 text-yellow-700"}">
                {isu.message}
              </div>
            {/each}
          </div>
        {:else}
          <p class="text-sm text-green-600">Tidak ada masalah ditemukan.</p>
        {/if}
        {#if namaBaru.length}
          <div class="p-3 border rounded text-sm space-y-2" style="border-color:var(--border)">
            <p>{namaBaru.length} nama belum ada di daftar {datasetPilih?.list_name}. Tambahkan hanya bila memang baru, bukan salah ketik:</p>
            <p class="max-h-32 overflow-y-auto">{namaBaru.join(", ")}</p>
            <button onclick={tambahKeDaftar} class="px-3 py-1.5 border rounded" style="border-color:var(--border)">
              Tambahkan ke daftar {datasetPilih?.list_name}
            </button>
          </div>
        {/if}
        {@render pesanGalat()}
        <div class="flex gap-2">
          <button onclick={() => langkah = "petakan"} class="px-4 py-2 border rounded text-sm">← Kembali</button>
          {#if hasilValidasi.result !== "gagal"}
            <button onclick={() => langkah = "konfirmasi"} class="px-4 py-2 bg-blue-600 text-white rounded text-sm">Lanjut →</button>
          {/if}
        </div>
      {/if}
    </div>

  <!-- Langkah 4: Konfirmasi -->
  {:else if langkah === "konfirmasi"}
    <div class="space-y-4">
      <p class="text-sm">{sesi.reduce((n, s) => n + s.rows.length, 0)} baris siap diimpor ke {datasetPilih?.name}{sesi.length > 1 ? `, untuk periode ${sesi.map(s => s.periode).join(", ")}` : sesi[0]?.periode ? `, periode ${sesi[0].periode}` : ""}. Impor bisa dibatalkan sesudahnya.</p>
      {@render pesanGalat()}
      <div class="flex gap-2">
        <button onclick={() => langkah = "validasi"} class="px-4 py-2 border rounded text-sm">← Kembali</button>
        <button onclick={komitImpor} disabled={loading} class="px-4 py-2 bg-green-600 text-white rounded text-sm">
          {loading ? "Mengimpor..." : "Impor Sekarang"}
        </button>
      </div>
    </div>

  <!-- Langkah 5: Selesai -->
  {:else if langkah === "selesai" && hasilKomit}
    <div class="space-y-4">
      <div class="p-4 bg-green-50 border border-green-200 rounded">
        <p class="font-semibold text-green-700">Impor Berhasil</p>
        <p class="text-sm mt-1">{hasilKomit.inserted} nilai ditambahkan, {hasilKomit.skipped} nilai dilewati karena sudah ada.</p>
      </div>
      {#if perubahan.length}
        <div class="p-4 rounded border text-sm" style="background:#fffbeb;border-color:#fde68a;color:#92400e">
          <p>{perubahan.length} nilai di berkas berbeda dari yang sudah tersimpan. Nilai tersimpan tidak ditimpa.{perbedaanLain ? ` ${perbedaanLain} nilai lagi ada di periode lain; periksa lewat Kualitas Data.` : ""}</p>
          <button onclick={() => dlgPerbaikan = true} class="mt-2 px-3 py-1.5 border rounded bg-white" style="border-color:#fcd34d">
            Tinjau dan perbaiki
          </button>
        </div>
      {/if}
      {#if pesanPerbaikan}<p class="text-sm text-green-700" role="status">{pesanPerbaikan}</p>{/if}
      {@render pesanGalat()}
      <div class="flex flex-wrap gap-2">
        <a href={tautanKualitas(datasetId, sesi[0]?.periode ?? periodValue)} class="px-4 py-2 bg-blue-600 text-white rounded text-sm">Periksa kualitas data</a>
        <button onclick={imporLain} class="px-4 py-2 border rounded text-sm bg-white" style="border-color:var(--border)">Impor berkas lain</button>
        <a href="/?dataset={datasetId}" class="px-4 py-2 border rounded text-sm bg-white" style="border-color:var(--border)">Lihat di Beranda</a>
        {#if !konfirmasiUndo}
          <button onclick={() => konfirmasiUndo = true} class="px-4 py-2 border border-red-300 text-red-600 rounded text-sm">
            Batalkan Impor Ini
          </button>
        {/if}
      </div>
      {#if konfirmasiUndo}
        <div class="p-3 border border-red-200 bg-red-50 rounded text-sm space-y-2">
          <p>Semua {hasilKomit.inserted} nilai dari impor ini akan dihapus dari dataset. Pembatalan tercatat di riwayat perubahan.</p>
          <div class="flex gap-2">
            <button onclick={undoBatch} disabled={loading}
              class="px-3 py-1.5 bg-red-600 text-white rounded text-sm disabled:opacity-50">
              {loading ? "Membatalkan..." : "Ya, batalkan impor"}
            </button>
            <button onclick={() => konfirmasiUndo = false} class="px-3 py-1.5 border rounded text-sm">Tidak jadi</button>
          </div>
        </div>
      {/if}
    </div>
  {/if}
</div>

<DialogPerbaikan
  bind:terbuka={dlgPerbaikan}
  {datasetId}
  periode={periodePerbaikan}
  status={statusPeriode}
  {perubahan}
  onselesai={(n) => { perubahan = []; pesanPerbaikan = `${n} nilai diperbaiki.`; }}
/>
