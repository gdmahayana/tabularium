<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { goto } from '$app/navigation';
  import { api, type Dataset, type BuatDatasetInput, type DatasetPeriod, type DaftarAcuan, type ItemArsip } from '#lib/api';
  import { label } from '#lib/labels';
  import { acuanBerisi, ringkasAcuan } from '#lib/format-acuan';
  import DialogBaru from '#lib/acuan/DialogBaru.svelte';
  import LencanaAcuan from '#lib/acuan/LencanaAcuan.svelte';
  import DaftarArsip from '#lib/arsip/DaftarArsip.svelte';
  import ImporIsian from '#lib/ImporIsian.svelte';
  import StatusBadge from '#lib/ui/StatusBadge.svelte';

  let datasets = $state<Dataset[]>([]);
  /** Periode terbaru per dataset (status pemeriksaan per periode, KF-01). */
  let terbaru  = $state<Record<number, DatasetPeriod | undefined>>({});
  let arsip    = $state<ItemArsip[]>([]);
  let loading  = $state(true);
  let error    = $state('');
  let tampil_form = $state(page.url.searchParams.has('baru'));
  let dlg_acuan = $state(false);

  // Form buat dataset
  let form = $state<BuatDatasetInput>({
    name: '', description: '', domain: '',
    period_type: 'tahunan', owner: '', source: '',
  });
  let form_loading = $state(false);
  let form_error   = $state('');

  // Apa yang diwakili satu baris: tingkat wilayah, daftar buatan sendiri, daftar baru, atau tanpa acuan.
  let daftar_acuan = $state<DaftarAcuan[]>([]);
  let acuan = $state('');
  // Baris bebas: satu baris satu barang atau kegiatan; `acuan` lalu berarti rincian rekapnya.
  let bentuk = $state<'acuan' | 'rincian' | 'pegawai'>('acuan');
  const bebas = $derived(bentuk !== 'acuan');
  let sebutan_baris = $state('');
  let nama_daftar = $state('');
  let isi_daftar = $state('');
  const daftar_berisi = $derived(acuanBerisi(daftar_acuan));
  const umum = $derived(daftar_acuan.filter((d) => d.kind === 'umum'));
  const wilayah = $derived(daftar_acuan.filter((d) => d.kind === 'wilayah' && d.jumlah > 0));

  // Dataset Indeks Desa siap pakai: ditawarkan sampai dipasang.
  let ada_indeks = $state(true);
  let memasang = $state(false);
  async function pasang_indeks(list_id: number) {
    memasang = true; error = '';
    try { await api.indeksDesa.pasang(list_id); await muat(); }
    catch (e) { error = String(e); }
    finally { memasang = false; }
  }

  const TIPE_PERIODE = [
    { value: 'tahunan',       label: 'Tahunan' },
    { value: 'semesteran',    label: 'Semesteran' },
    { value: 'triwulanan',    label: 'Triwulanan' },
    { value: 'bulanan',       label: 'Bulanan' },
    { value: 'tanggal',       label: 'Tanggal' },
    { value: 'tanpa_periode', label: 'Tanpa Periode' },
  ];

  async function muat() {
    loading = true; error = '';
    try {
      [datasets, daftar_acuan, arsip] = await Promise.all([
        api.dataset.daftar(), api.acuan.daftar(), api.arsip.daftar().then((a) => a.dataset),
      ]);
      ada_indeks = await api.indeksDesa.terpasang();
      const ps = await Promise.all(datasets.map((d) => api.periode.daftar(d.id)));
      terbaru = Object.fromEntries(datasets.map((d, i) => [d.id, ps[i]?.[0]]));
    }
    catch (e) { error = String(e); }
    finally { loading = false; }
  }

  const satu_baris = $derived(bentuk === 'pegawai' ? 'pegawai' : sebutan_baris.trim());

  async function simpan_dataset() {
    if (!form.name.trim()) { form_error = 'Nama dataset wajib diisi.'; return; }
    if (!acuan) { form_error = bebas ? 'Pilih rincian rekapnya.' : 'Pilih apa yang diwakili satu baris.'; return; }
    if (bentuk === 'rincian' && !sebutan_baris.trim()) { form_error = 'Tulis sebutan satu baris, misalnya barang.'; return; }
    form_loading = true; form_error = '';
    try {
      if (acuan === 'baru') {
        // Daftar dan dataset disimpan terpisah: bila dataset gagal, daftarnya tetap terpilih.
        const id_baru = await api.acuan.buat(nama_daftar, isi_daftar.split('\n'));
        daftar_acuan = await api.acuan.daftar();
        acuan = String(id_baru);
      }
      // Pilihan wilayah berbentuk "desa:1": tingkat baris dan id daftarnya.
      const [tingkat, id_wilayah] = acuan.includes(':') ? acuan.split(':') : [undefined, undefined];
      const list_id = acuan === 'tanpa' ? 0 : Number(id_wilayah ?? acuan);
      const sebutan = tingkat === 'desa' ? 'desa atau kelurahan' : (tingkat ?? umum.find((d) => d.id === list_id)?.name);
      await api.dataset.buat({
        ...form,
        description: form.description || undefined,
        domain:      form.domain      || undefined,
        row_kind:    bebas ? 'bebas' : 'acuan',
        row_noun:    bebas ? satu_baris : undefined,
        row_preset:  bentuk === 'pegawai' ? 'pegawai' : undefined,
        grain_desc:  bebas ? `Satu ${satu_baris}` : acuan === 'tanpa' ? 'Satu nilai keseluruhan per periode' : `Satu ${sebutan} per periode`,
        list_id,
        row_level:   tingkat,
        owner:       form.owner       || undefined,
        source:      form.source      || undefined,
      });
      tampil_form = false;
      acuan = ''; bentuk = 'acuan'; sebutan_baris = ''; nama_daftar = ''; isi_daftar = '';
      form = { name: '', description: '', domain: '', period_type: 'tahunan', owner: '', source: '' };
      await muat();
    } catch (e) { form_error = String(e); }
    finally { form_loading = false; }
  }


  onMount(muat);
</script>

<div class="p-6">
  <div class="flex items-center justify-between mb-6">
    <h1 class="text-xl font-semibold">Katalog</h1>
    <div class="flex gap-2">
      <ImporIsian label="Impor susunan dataset" onselesai={muat} />
      <button
        onclick={() => dlg_acuan = true}
        class="px-3 py-1.5 rounded-md text-sm border bg-white"
        style="border-color:var(--border)"
      >
        + Daftar Acuan Baru
      </button>
      <button
        onclick={() => tampil_form = !tampil_form}
        class="px-3 py-1.5 rounded-md text-sm text-white transition-colors"
        style="background:var(--primary)"
      >
        + Dataset Baru
      </button>
    </div>
  </div>

  <!-- Form buat dataset -->
  {#if tampil_form}
    <div class="mb-6 rounded-lg border p-4" style="background:var(--surface);border-color:var(--border)">
      <h2 class="font-medium mb-4">Dataset Baru</h2>
      <div class="grid grid-cols-2 gap-3">
        <div class="col-span-2">
          <label class="block text-sm mb-1">Nama <span class="text-red-500">*</span></label>
          <input bind:value={form.name} class="w-full border rounded px-2 py-1.5 text-sm"
                 style="border-color:var(--border)" placeholder="mis. Data Pembinaan PKK" />
        </div>
        <div class="col-span-2">
          <label class="block text-sm mb-1">Deskripsi</label>
          <textarea bind:value={form.description} rows="2"
                    class="w-full border rounded px-2 py-1.5 text-sm resize-none"
                    style="border-color:var(--border)"></textarea>
        </div>
        <div>
          <label class="block text-sm mb-1">Domain</label>
          <input bind:value={form.domain} class="w-full border rounded px-2 py-1.5 text-sm"
                 style="border-color:var(--border)" placeholder="mis. pemberdayaan" />
        </div>
        <div>
          <label class="block text-sm mb-1">Tipe Periode</label>
          <select bind:value={form.period_type} class="w-full border rounded px-2 py-1.5 text-sm"
                  style="border-color:var(--border)">
            {#each TIPE_PERIODE as t}
              <option value={t.value}>{t.label}</option>
            {/each}
          </select>
        </div>
        <fieldset class="col-span-2 text-sm">
          <legend class="mb-1">Bentuk data</legend>
          <label class="flex items-start gap-2">
            <input type="radio" bind:group={bentuk} value="acuan" class="mt-1" />
            <span>Angka per wilayah, OPD, atau daftar lain</span>
          </label>
          <label class="flex items-start gap-2 mt-1">
            <input type="radio" bind:group={bentuk} value="rincian" class="mt-1" />
            <span>Daftar rincian, misalnya aset per barang atau kegiatan
              <span class="block text-xs" style="color:var(--muted)">Rekapnya dihitung sendiri. Kolomnya dibuat dari berkas yang diimpor.</span></span>
          </label>
          <label class="flex items-start gap-2 mt-1">
            <input type="radio" bind:group={bentuk} value="pegawai" class="mt-1" />
            <span>Daftar pegawai per orang
              <span class="block text-xs" style="color:var(--muted)">Sudah berisi kolom NIP, nama, status, golongan, jabatan, dan jenis kelamin. NIP dan nama hanya tampil di tabel data; yang keluar rekapnya.</span></span>
          </label>
        </fieldset>
        {#if bentuk === 'rincian'}
          <div class="col-span-2">
            <label for="sebutan" class="block text-sm mb-1">Satu baris adalah satu <span class="text-red-500">*</span></label>
            <input id="sebutan" bind:value={sebutan_baris} class="w-full border rounded px-2 py-1.5 text-sm"
                   style="border-color:var(--border)" placeholder="mis. barang" />
          </div>
        {/if}
        <div class="col-span-2">
          <label for="acuan" class="block text-sm mb-1">{bebas ? 'Rekap dirinci per' : 'Satu baris mewakili'} <span class="text-red-500">*</span></label>
          <select id="acuan" bind:value={acuan} class="w-full border rounded px-2 py-1.5 text-sm"
                  style="border-color:var(--border)">
            <option value="" disabled>Pilih</option>
            <optgroup label="Tanpa acuan">
              <option value="tanpa">{bebas ? 'Tidak dirinci, cukup jumlah keseluruhan' : 'Satu nilai untuk semuanya, misalnya total anggaran'}</option>
            </optgroup>
            <optgroup label="Wilayah">
              {#each wilayah as d (d.id)}
                <option value="desa:{d.id}">Desa atau kelurahan{wilayah.length > 1 ? `, ${d.name}` : ''}</option>
                <option value="kecamatan:{d.id}">Kecamatan{wilayah.length > 1 ? `, ${d.name}` : ''}</option>
              {:else}
                <option disabled>Belum ada. Ambil dulu lewat tombol Daftar Acuan Baru.</option>
              {/each}
            </optgroup>
            <optgroup label="Daftar buatan sendiri">
              {#each umum as d (d.id)}<option value={String(d.id)}>{d.name} ({d.jumlah} baris)</option>{/each}
              <option value="baru">Buat daftar baru, misalnya OPD, sekolah, atau pasar</option>
            </optgroup>
          </select>
        </div>
        {#if acuan === 'baru'}
          <div class="col-span-2 rounded border p-3 grid gap-3" style="border-color:var(--border)">
            <div>
              <label for="nama-daftar" class="block text-sm mb-1">Nama daftar <span class="text-red-500">*</span></label>
              <input id="nama-daftar" bind:value={nama_daftar} class="w-full border rounded px-2 py-1.5 text-sm"
                     style="border-color:var(--border)" placeholder="mis. OPD" />
            </div>
            <div>
              <label for="isi-daftar" class="block text-sm mb-1">Isi daftar, satu nama per baris <span class="text-red-500">*</span></label>
              <textarea id="isi-daftar" bind:value={isi_daftar} rows="5"
                        class="w-full border rounded px-2 py-1.5 text-sm" style="border-color:var(--border)"
                        placeholder={'Dinas Contoh A\nDinas Contoh B'}></textarea>
              <p class="text-xs mt-1" style="color:var(--muted)">Bisa ditempel dari Excel. Daftar ini bisa dipakai dataset lain.</p>
            </div>
          </div>
        {/if}
        <div>
          <label class="block text-sm mb-1">Penanggung Jawab</label>
          <input bind:value={form.owner} class="w-full border rounded px-2 py-1.5 text-sm"
                 style="border-color:var(--border)" placeholder="mis. nama bidang atau instansi" />
        </div>
        <div>
          <label class="block text-sm mb-1">Sumber</label>
          <input bind:value={form.source} class="w-full border rounded px-2 py-1.5 text-sm"
                 style="border-color:var(--border)" />
        </div>
      </div>

      {#if form_error}
        <p class="mt-3 text-sm text-red-600">{form_error}</p>
      {/if}

      <div class="mt-4 flex gap-2">
        <button onclick={simpan_dataset} disabled={form_loading}
                class="px-3 py-1.5 rounded text-sm text-white disabled:opacity-50"
                style="background:var(--primary)">
          {form_loading ? 'Menyimpan...' : 'Simpan'}
        </button>
        <button onclick={() => { tampil_form = false; form_error = ''; }}
                class="px-3 py-1.5 rounded text-sm border"
                style="border-color:var(--border)">
          Batal
        </button>
      </div>
    </div>
  {/if}

  {#if !loading && !ada_indeks && wilayah.length > 0}
    <div class="mb-4 rounded-lg border p-3 flex flex-wrap items-center gap-3 text-sm"
         style="border-color:var(--border);background:var(--surface)">
      <span class="grow">Dataset <b>Indeks Desa</b> siap pakai, lengkap dengan indikator dan dasbornya.</span>
      {#each wilayah as d (d.id)}
        <button onclick={() => pasang_indeks(d.id)} disabled={memasang}
                class="px-3 py-1.5 rounded border disabled:opacity-50" style="border-color:var(--border)">
          Pasang{wilayah.length > 1 ? ` untuk ${d.name}` : ''}
        </button>
      {/each}
    </div>
  {/if}

  <!-- Semua data: dataset, lalu daftar acuan yang dipakai barisnya -->
  {#if loading}
    <p class="text-sm" style="color:var(--muted)">Memuat...</p>
  {:else if error}
    <p class="text-sm text-red-600">{error}</p>
  {:else if datasets.length === 0 && daftar_berisi.length === 0}
    <div class="rounded-lg border p-8 text-center" style="border-color:var(--border)">
      <p class="text-sm" style="color:var(--muted)">Belum ada data. Buat dataset pertama, atau ambil daftar wilayah dari rujukan nasional lewat Daftar Acuan Baru.</p>
    </div>
  {:else}
    <div class="rounded-lg border overflow-hidden" style="border-color:var(--border)">
      <table class="w-full text-sm">
        <thead style="background:#f3f4f6">
          <tr>
            <th class="text-left px-4 py-2 font-medium">Nama</th>
            <th class="text-left px-4 py-2 font-medium">Satu baris mewakili</th>
            <th class="text-left px-4 py-2 font-medium">Periode</th>
            <th class="text-left px-4 py-2 font-medium">Status periode terbaru</th>
          </tr>
        </thead>
        <tbody>
          {#each datasets as d}
            <tr class="border-t hover:bg-gray-50 cursor-pointer transition-colors"
                style="border-color:var(--border)"
                onclick={() => goto(`/katalog/${d.id}`)}>
              <td class="px-4 py-2.5 font-medium"><a href="/katalog/{d.id}">{d.name}</a></td>
              <td class="px-4 py-2.5" style="color:var(--muted)">{d.row_kind === 'bebas' ? d.grain_desc ?? 'Baris bebas' : d.list_kind === 'umum' ? d.list_name : d.list_kind === 'tunggal' ? 'Nilai keseluruhan' : label('tingkat_wilayah', d.row_level)}</td>
              <td class="px-4 py-2.5" style="color:var(--muted)">{label('tipe_periode', d.period_type)}</td>
              <td class="px-4 py-2.5">
                {#if terbaru[d.id]}
                  <span class="mr-1">{terbaru[d.id]?.period_value}</span>
                  <StatusBadge status={terbaru[d.id]?.status ?? null} />
                {:else}
                  <span style="color:var(--muted)">Belum ada data</span>
                {/if}
              </td>
            </tr>
          {/each}
          {#each daftar_berisi as d (d.id)}
            <tr class="border-t hover:bg-gray-50 cursor-pointer transition-colors"
                style="border-color:var(--border)"
                onclick={() => goto(`/katalog/acuan/${d.id}`)}>
              <td class="px-4 py-2.5 font-medium"><a href="/katalog/acuan/{d.id}" class="mr-2">{d.name}</a><LencanaAcuan /></td>
              <td class="px-4 py-2.5" style="color:var(--muted)" colspan="3">{ringkasAcuan(d)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}

  {#if !loading}
    <DaftarArsip judul="Dataset yang diarsipkan" daftar={arsip}
      onpulihkan={async (d) => { await api.dataset.pulihkan(d.id); await muat(); }} />
  {/if}
</div>

<DialogBaru bind:terbuka={dlg_acuan} onselesai={(id) => goto(`/katalog/acuan/${id}`)} />
