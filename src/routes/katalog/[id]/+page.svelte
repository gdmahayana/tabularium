<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { afterNavigate, goto } from '$app/navigation';
  import { api, type Dataset, type Variable, type BuatVariableInput,
           type MetadataVariabel } from '#lib/api';
  import ImporIsian from '#lib/ImporIsian.svelte';
  import Tabs from '#lib/ui/Tabs.svelte';
  import TabBaris from '#lib/baris/TabBaris.svelte';
  import TabKolom from '#lib/baris/TabKolom.svelte';
  import TabRekap from '#lib/baris/TabRekap.svelte';
  import DaftarRiwayat from '#lib/riwayat/DaftarRiwayat.svelte';
  import StatusPeriode from '#lib/StatusPeriode.svelte';
  import TabMetadata from '#lib/metadata/TabMetadata.svelte';
  import DialogVariabel from '#lib/metadata/DialogVariabel.svelte';
  import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';
  import Button from '#lib/ui/Button.svelte';
  import DialogDataset from '#lib/DialogDataset.svelte';
  import { jagaIsian, tanyaDulu } from '#lib/belum-simpan.svelte';
  import { pesanArsip, pindahkan } from '#lib/format-arsip';
  import { label, adalahStatusNilaiKosong } from '#lib/labels';
  import { formatAngka } from '#lib/format';

  const id = Number(page.params.id);
  let dataset   = $state<Dataset | null>(null);
  let variabel  = $state<Variable[]>([]);
  type NamaTab = 'variabel' | 'kolom' | 'rekap' | 'metadata' | 'data' | 'status' | 'riwayat';
  const TAB_LANGSUNG: NamaTab[] = ['variabel', 'metadata', 'data', 'status'];
  const bebas = $derived(dataset?.row_kind === 'bebas');
  /** Sebutan rincian rekap baris bebas. */
  const rincian = $derived(
    dataset?.list_kind === 'tunggal' ? null
      : dataset?.list_kind === 'umum' ? dataset.list_name
      : dataset?.row_level === 'kecamatan' ? 'kecamatan' : 'desa');
  let tab       = $state<NamaTab>('variabel');
  afterNavigate(() => { tab = TAB_LANGSUNG.find((t) => t === page.url.searchParams.get('tab')) ?? tab; });
  let ubah_var  = $state<MetadataVariabel | null>(null);
  let obs_period = $state('');
  let obs = $state<{periods:string[];period:string;variabel:{id:number;name:string;code:string}[];baris:Record<string,unknown>[];total:number;ditampilkan:number}|null>(null);
  let obs_loading = $state(false);
  let cari_baris = $state('');
  const obs_tampil = $derived.by(() => {
    const kata = cari_baris.trim().toLowerCase();
    const semua = obs?.baris ?? [];
    return kata ? semua.filter((b) => String(b.unit_name).toLowerCase().includes(kata)) : semua;
  });
  const sebutan_baris = $derived(
    dataset?.list_kind === 'umum' ? dataset.list_name : dataset?.list_kind === 'tunggal' ? 'Data' : 'Wilayah');
  /** Angka rata kanan supaya mudah dibandingkan; selain angka rata kiri. */
  const kolom_angka = $derived(new Set(variabel.filter((v) => ['integer', 'decimal'].includes(v.data_type)).map((v) => v.id)));
  let loading   = $state(true);
  let error     = $state('');

  // Form variabel
  let tampil_form_var = $state(false);
  let form_var = $state<BuatVariableInput>({
    dataset_id: id, name: '', code: '', data_type: 'integer',
    unit: '', concept: '', definition: '', is_required: false,
  });
  let form_var_loading = $state(false);
  let form_var_error   = $state('');

  const TIPE_DATA = [
    { value: 'integer',  label: 'Bilangan bulat' },
    { value: 'decimal',  label: 'Bilangan desimal' },
    { value: 'text',     label: 'Teks' },
    { value: 'date',     label: 'Tanggal' },
    { value: 'boolean',  label: 'Ya/Tidak' },
    { value: 'category', label: 'Kategori' },
  ];

  async function muat() {
    loading = true; error = '';
    try {
      [dataset, variabel] = await Promise.all([
        api.dataset.ambil(id),
        api.variable.daftar(id),
      ]);
      if (dataset.row_kind === 'bebas' && tab === 'variabel') {
        const minta = page.url.searchParams.get('tab');
        tab = minta === 'kolom' || minta === 'rekap' ? minta : 'data';
      } else if (dataset.row_kind !== 'bebas') {
        // Yang paling sering dicari adalah datanya; dataset kosong dibuka di tab Variabel.
        if (!page.url.searchParams.has('tab') && (await api.periode.daftar(id)).length) tab = 'data';
        await ganti_tab(tab);
      }
    } catch (e) { error = String(e); }
    finally { loading = false; }
  }

  async function simpan_variabel() {
    if (!form_var.name.trim()) { form_var_error = 'Nama wajib diisi.'; return; }
    if (!form_var.code.trim()) { form_var_error = 'Kode wajib diisi.'; return; }
    form_var_loading = true; form_var_error = '';
    try {
      await api.variable.buat({
        ...form_var,
        unit:       form_var.unit       || undefined,
        concept:    form_var.concept    || undefined,
        definition: form_var.definition || undefined,
      });
      tampil_form_var = false;
      form_var = { dataset_id: id, name: '', code: '', data_type: 'integer',
                   unit: '', concept: '', definition: '', is_required: false };
      variabel = await api.variable.daftar(id);
    } catch (e) { form_var_error = String(e); }
    finally { form_var_loading = false; }
  }

  async function buka_ubah(var_id: number) {
    try { ubah_var = (await api.metadata.variabel(id)).find((v) => v.variable_id === var_id) ?? null; }
    catch (e) { error = String(e); }
  }

  async function segarkan() {
    variabel = await api.variable.daftar(id);
  }

  let arsip_target = $state<{ id: number; nama: string } | null>(null);
  let dlg_arsip = $state(false);

  function arsipkan(var_id: number, nama: string) {
    arsip_target = { id: var_id, nama };
    dlg_arsip = true;
  }

  async function konfirmasi_arsip() {
    if (!arsip_target) return;
    await api.variable.arsipkan(arsip_target.id);
    variabel = await api.variable.daftar(id);
    arsip_target = null;
  }

  let dlg_ubah_ds = $state(false);
  let dlg_arsip_ds = $state(false);
  let pesan_arsip_ds = $state('');
  let galat_ds = $state('');

  async function buka_arsip_ds() {
    galat_ds = '';
    try {
      pesan_arsip_ds = pesanArsip('dataset', dataset?.name ?? '', await api.dataset.dampakArsip(id));
      dlg_arsip_ds = true;
    } catch (e) { galat_ds = String(e); }
  }

  async function pulihkan_ds() {
    galat_ds = '';
    try { await api.dataset.pulihkan(id); await muat(); }
    catch (e) { galat_ds = String(e); }
  }

  /** Urutan yang sedang diatur; null bila tidak sedang mengatur. */
  let urutan = $state<Variable[] | null>(null);
  let urutan_proses = $state(false);
  let urutan_galat = $state('');
  const urutan_berubah = $derived(urutan !== null && urutan.some((v, i) => v.id !== variabel[i]?.id));
  jagaIsian(() => urutan_berubah);

  async function simpan_urutan() {
    if (!urutan) return;
    urutan_proses = true; urutan_galat = '';
    try {
      await api.variable.aturUrutan(id, urutan.map((v) => v.id));
      variabel = await api.variable.daftar(id);
      urutan = null;
      obs = null;
    } catch (e) { urutan_galat = String(e); }
    finally { urutan_proses = false; }
  }

  async function ganti_tab(val: string) {
    if (val === 'data' && !obs && !bebas) {
      obs_loading = true;
      try { obs = await api.observasi.daftar(id); }
      catch (err) { error = String(err); }
      finally { obs_loading = false; }
    }
  }

  onMount(muat);
</script>

{#if loading}
  <div class="p-6 text-sm" style="color:var(--muted)">Memuat...</div>
{:else if error}
  <div class="p-6 text-sm text-red-600">{error}</div>
{:else if dataset}
  <div class="p-6">
    <!-- Header -->
    <div class="mb-6">
      <button onclick={() => goto('/katalog')}
              class="text-sm mb-2 hover:underline" style="color:var(--muted)">
        ← Katalog
      </button>
      <div class="flex items-start justify-between">
        <div>
          <h1 class="text-xl font-semibold">{dataset.name}</h1>
          {#if dataset.description}
            <p class="text-sm mt-1" style="color:var(--muted)">{dataset.description}</p>
          {/if}
        </div>
        {#if !dataset.archived_at}
          <div class="flex gap-2 shrink-0">
            <Button onclick={() => (dlg_ubah_ds = true)}>Ubah nama</Button>
            <Button onclick={() => tanyaDulu(buka_arsip_ds)}>Arsipkan</Button>
          </div>
        {/if}
      </div>
      {#if galat_ds}<p class="mt-2 text-sm" style="color:var(--danger)" role="alert">{galat_ds}</p>{/if}
      <!-- Metadata ringkas -->
      <div class="mt-3 flex flex-wrap gap-4 text-sm" style="color:var(--muted)">
        {#if dataset.domain}<span>Domain: <strong>{dataset.domain}</strong></span>{/if}
        <span>Periode: <strong>{label('tipe_periode', dataset.period_type)}</strong></span>
        {#if dataset.grain_desc}<span>Satu baris: <strong>{dataset.grain_desc}</strong></span>{/if}
        {#if dataset.owner}<span>PJ: <strong>{dataset.owner}</strong></span>{/if}
      </div>
    </div>

    {#if dataset.archived_at}
      <div class="rounded-lg border p-4 mb-6 flex flex-wrap items-center justify-between gap-3 text-sm"
           style="background:#fffbeb;border-color:#fde68a">
        <p>Dataset ini diarsipkan. Pulihkan untuk melihat dan mengubah isinya.</p>
        <Button varian="utama" onclick={pulihkan_ds}>Pulihkan</Button>
      </div>
      <DaftarRiwayat saringan={{ dataset_id: id, jenis: '', dari: null, sampai: null }} />
    {:else}
    <!-- Tab -->
    <Tabs
      tabs={[
        ...(bebas
          ? [
              { nilai: 'data', label: 'Data' },
              { nilai: 'kolom', label: 'Kolom' },
              { nilai: 'rekap', label: 'Rekap' },
              { nilai: 'metadata', label: 'Metadata' },
            ]
          : [
              { nilai: 'data', label: 'Data' },
              { nilai: 'variabel', label: 'Variabel' },
              { nilai: 'metadata', label: 'Metadata' },
            ]),
        { nilai: 'status', label: 'Status per periode' },
        { nilai: 'riwayat', label: 'Riwayat perubahan' },
      ]}
      bind:aktif={tab}
      jaga
      onganti={ganti_tab}
    />

    {#if tab === 'kolom'}
      <TabKolom datasetId={id} onberubah={segarkan} />
    {:else if tab === 'rekap'}
      <TabRekap datasetId={id} {rincian} onberubah={segarkan} />
    {:else if tab === 'data' && bebas}
      <TabBaris {dataset} periodeAwal={page.url.searchParams.get('periode')} onberubah={segarkan} />
    {/if}

    <!-- Tab: Status per periode -->
    {#if tab === 'status'}
      <StatusPeriode datasetId={id} />
    {/if}

    <!-- Tab: Metadata -->
    {#if tab === 'metadata'}
      <TabMetadata datasetId={id} onberubah={segarkan} />
    {/if}

    <!-- Tab: Variabel -->
    {#if tab === 'variabel'}
      <div class="flex justify-end items-center gap-2 mb-3">
        {#if urutan}
          {#if urutan_galat}<span class="text-sm" style="color:var(--danger)" role="alert">{urutan_galat}</span>{/if}
          <Button onclick={() => { urutan = null; urutan_galat = ''; }} disabled={urutan_proses}>Batal</Button>
          <Button varian="utama" onclick={simpan_urutan} disabled={urutan_proses || !urutan_berubah}>
            {urutan_proses ? 'Menyimpan…' : 'Simpan urutan'}
          </Button>
        {:else}
        {#if variabel.length > 1}
          <Button onclick={() => { urutan = [...variabel]; tampil_form_var = false; }}>Atur urutan</Button>
        {/if}
        <ImporIsian lembar={['Variabel']} datasetId={id} onselesai={muat} />
        <button onclick={() => tampil_form_var = !tampil_form_var}
                class="px-3 py-1.5 rounded text-sm text-white"
                style="background:var(--primary)">
          + Variabel Baru
        </button>
        {/if}
      </div>

      {#if tampil_form_var}
        <div class="mb-4 rounded-lg border p-4" style="background:var(--surface);border-color:var(--border)">
          <h3 class="font-medium mb-3">Variabel Baru</h3>
          <div class="grid grid-cols-2 gap-3">
            <div>
              <label class="block text-sm mb-1">Nama <span class="text-red-500">*</span></label>
              <input bind:value={form_var.name} class="w-full border rounded px-2 py-1.5 text-sm"
                     style="border-color:var(--border)" placeholder="mis. Jumlah kelompok PKK" />
            </div>
            <div>
              <label class="block text-sm mb-1">Kode <span class="text-red-500">*</span></label>
              <input bind:value={form_var.code} class="w-full border rounded px-2 py-1.5 text-sm font-mono"
                     style="border-color:var(--border)" placeholder="mis. jumlah_kelompok_pkk" />
            </div>
            <div>
              <label class="block text-sm mb-1">Tipe Data</label>
              <select bind:value={form_var.data_type} class="w-full border rounded px-2 py-1.5 text-sm"
                      style="border-color:var(--border)">
                {#each TIPE_DATA as t}
                  <option value={t.value}>{t.label}</option>
                {/each}
              </select>
            </div>
            <div>
              <label class="block text-sm mb-1">Satuan</label>
              <input bind:value={form_var.unit} class="w-full border rounded px-2 py-1.5 text-sm"
                     style="border-color:var(--border)" placeholder="mis. kelompok, orang, rupiah" />
            </div>
            <div class="col-span-2">
              <label class="block text-sm mb-1">Konsep / Definisi</label>
              <textarea bind:value={form_var.definition} rows="2"
                        class="w-full border rounded px-2 py-1.5 text-sm resize-none"
                        style="border-color:var(--border)"></textarea>
            </div>
            <div class="flex items-center gap-2">
              <input type="checkbox" id="wajib" bind:checked={form_var.is_required} />
              <label for="wajib" class="text-sm">Wajib diisi</label>
            </div>
          </div>
          {#if form_var_error}
            <p class="mt-2 text-sm text-red-600">{form_var_error}</p>
          {/if}
          <div class="mt-3 flex gap-2">
            <button onclick={simpan_variabel} disabled={form_var_loading}
                    class="px-3 py-1.5 rounded text-sm text-white disabled:opacity-50"
                    style="background:var(--primary)">
              {form_var_loading ? 'Menyimpan...' : 'Simpan'}
            </button>
            <button onclick={() => { tampil_form_var = false; form_var_error = ''; }}
                    class="px-3 py-1.5 rounded text-sm border" style="border-color:var(--border)">
              Batal
            </button>
          </div>
        </div>
      {/if}

      {#if variabel.length === 0}
        <div class="rounded-lg border p-6 text-center" style="border-color:var(--border)">
          <p class="text-sm" style="color:var(--muted)">Belum ada variabel.</p>
        </div>
      {:else}
        <div class="rounded-lg border overflow-hidden" style="border-color:var(--border)">
          <table class="w-full text-sm">
            <thead style="background:#f3f4f6">
              <tr>
                <th class="text-left px-4 py-2 font-medium">#</th>
                <th class="text-left px-4 py-2 font-medium">Nama</th>
                <th class="text-left px-4 py-2 font-medium">Kode</th>
                <th class="text-left px-4 py-2 font-medium">Tipe</th>
                <th class="text-left px-4 py-2 font-medium">Satuan</th>
                <th class="text-left px-4 py-2 font-medium">Wajib</th>
                <th class="px-4 py-2"></th>
              </tr>
            </thead>
            <tbody>
              {#each urutan ?? variabel as v, i (v.id)}
                <tr class="border-t" style="border-color:var(--border)">
                  <td class="px-4 py-2.5" style="color:var(--muted)">{i + 1}</td>
                  <td class="px-4 py-2.5 font-medium">{v.name}</td>
                  <td class="px-4 py-2.5 font-mono text-xs" style="color:var(--muted)">{v.code}</td>
                  <td class="px-4 py-2.5" style="color:var(--muted)">{label('tipe_data', v.data_type)}</td>
                  <td class="px-4 py-2.5" style="color:var(--muted)">{v.unit ?? '—'}</td>
                  <td class="px-4 py-2.5">{v.is_required ? '✓' : ''}</td>
                  <td class="px-4 py-2.5 text-right whitespace-nowrap">
                    {#if urutan}
                      <Button onclick={() => (urutan = pindahkan(urutan!, i, i - 1))} disabled={i === 0}
                              aria-label="Naikkan {v.name}" title="Naikkan">↑</Button>
                      <Button onclick={() => (urutan = pindahkan(urutan!, i, i + 1))} disabled={i === urutan.length - 1}
                              aria-label="Turunkan {v.name}" title="Turunkan">↓</Button>
                    {:else}
                    <button onclick={() => buka_ubah(v.id)}
                            class="text-xs hover:underline mr-3" style="color:var(--primary)">
                      Ubah
                    </button>
                    <button onclick={() => arsipkan(v.id, v.name)}
                            class="text-xs hover:underline" style="color:var(--muted)">
                      Arsipkan
                    </button>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}

    <!-- Tab: Data -->
    {:else if tab === 'data' && !bebas}
      <div class="mb-4 flex items-center gap-3">
        <span class="text-sm" style="color:var(--muted)">Periode:</span>
        <select
          onchange={async (e) => {
            obs_period = (e.target as HTMLSelectElement).value;
            obs_loading = true;
            try { obs = await api.observasi.daftar(id, obs_period); }
            catch (err) { error = String(err); }
            finally { obs_loading = false; }
          }}
          class="border rounded px-2 py-1 text-sm" style="border-color:var(--border)">
          {#if obs}
            {#each obs.periods as p}
              <option value={p} selected={p === obs.period}>{p}</option>
            {/each}
          {:else}
            <option>—</option>
          {/if}
        </select>
        {#if obs && obs.baris.length > 10}
          <input type="search" bind:value={cari_baris} placeholder="Cari {sebutan_baris?.toLowerCase()}"
                 aria-label="Cari {sebutan_baris?.toLowerCase()}" class="border rounded px-2 py-1 text-sm w-56" />
        {/if}
        <span class="text-xs" style="color:var(--muted)">
          {obs && cari_baris.trim()
            ? `${obs_tampil.length} dari ${obs.baris.length} baris cocok`
            : obs
            ? obs.ditampilkan < obs.total
              ? `menampilkan ${obs.ditampilkan} dari ${obs.total} baris`
              : obs.total + ' baris'
            : ''}
        </span>
      </div>

      {#if obs_loading}
        <p class="text-sm" style="color:var(--muted)">Memuat data...</p>
      {:else if !obs || obs.baris.length === 0}
        <div class="rounded-lg border p-8 text-center" style="border-color:var(--border)">
          <p class="text-sm" style="color:var(--muted)">
            Belum ada data. Impor atau isi langsung lewat menu <a href="/pengumpulan" class="underline">Templat dan impor</a>.
          </p>
        </div>
      {:else}
        <div class="border rounded-lg overflow-auto max-h-[calc(100vh-300px)] min-h-[240px] bg-white">
          <table class="w-full text-sm border-separate border-spacing-0">
            <thead>
              <tr>
                <th class="text-left px-4 py-2.5 font-medium sticky top-0 left-0 z-20 border-b align-bottom" style="background:var(--bg)">{sebutan_baris}</th>
                {#if dataset.list_kind === 'wilayah'}<th class="text-left px-4 py-2.5 font-medium text-xs sticky top-0 z-10 border-b align-bottom" style="background:var(--bg);color:var(--muted)">Tingkat</th>{/if}
                {#each obs.variabel as v}
                  <th class="{kolom_angka.has(v.id) ? 'text-right' : 'text-left'} px-4 py-2.5 font-medium sticky top-0 z-10 border-b align-bottom" style="background:var(--bg)">{v.name}</th>
                {/each}
              </tr>
            </thead>
            <tbody>
              {#each obs_tampil as baris (baris.unit_id ?? baris.unit_name)}
                <tr class="{baris.unit_level === 'kabupaten' ? 'bg-blue-50 font-medium' : baris.unit_level === 'kecamatan' ? 'bg-gray-50' : ''}">
                  <td class="px-4 py-2 border-b sticky left-0 z-[5] {baris.unit_level === 'kabupaten' ? 'bg-blue-50' : baris.unit_level === 'kecamatan' ? 'bg-gray-50' : 'bg-white'}">
                    {baris.unit_name}
                  </td>
                  {#if dataset?.list_kind === 'wilayah'}<td class="px-4 py-2 border-b text-xs" style="color:var(--muted)">{label('tingkat_wilayah', String(baris.unit_level))}</td>{/if}
                  {#each obs.variabel as v}
                    <td class="px-4 py-2 border-b {kolom_angka.has(v.id) ? 'text-right tabular-nums' : 'text-left'}">
                      {#if baris[v.code] === null || baris[v.code] === undefined}
                        <span style="color:var(--muted)" title="Belum ada nilai">—</span>
                      {:else if adalahStatusNilaiKosong(baris[v.code])}
                        <span class="italic font-sans" style="color:var(--muted)">{label('status_nilai', baris[v.code] as string)}</span>
                      {:else}
                        {formatAngka(baris[v.code])}
                      {/if}
                    </td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        <p class="mt-2 text-xs" style="color:var(--muted)">
          — berarti belum ada nilai untuk baris itu. <em>Kosong</em>, <em>Tidak berlaku</em>, dan <em>Tidak diketahui</em> adalah keterangan yang diisi; 0 adalah nilai nol sebenarnya.
        </p>
      {/if}

    <!-- Tab: Riwayat Perubahan -->
    {:else if tab === 'riwayat'}
      <DaftarRiwayat saringan={{ dataset_id: id, jenis: '', dari: null, sampai: null }} />
    {/if}
    {/if}
  </div>
  <DialogDataset bind:terbuka={dlg_ubah_ds} {dataset} ondisimpan={(d) => (dataset = d)} />
{/if}

<ConfirmDialog
  bind:terbuka={dlg_arsip_ds}
  judul="Arsipkan dataset?"
  pesan={pesan_arsip_ds}
  labelKonfirmasi="Arsipkan"
  onkonfirmasi={async () => { await api.dataset.arsipkan(id); await goto('/katalog'); }}
/>

<ConfirmDialog
  bind:terbuka={dlg_arsip}
  judul="Arsipkan variabel?"
  pesan={`Variabel "${arsip_target?.nama ?? ''}" tidak dihapus. Variabel disembunyikan dari daftar dan formulir; nilai yang sudah ada tetap tersimpan dan tercatat di riwayat.`}
  labelKonfirmasi="Arsipkan"
  onkonfirmasi={konfirmasi_arsip}
/>

<DialogVariabel bind:variabel={ubah_var} ondisimpan={segarkan} />
