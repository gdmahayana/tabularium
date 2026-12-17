<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "#lib/api";

  let jumlah_dataset = $state(0);
  let jumlah_variable = $state(0);
  let jumlah_indikator = $state(0);
  let jumlah_usang = $state(0);
  let loading = $state(true);

  onMount(async () => {
    try {
      const datasets = await api.dataset.daftar();
      jumlah_dataset = datasets.length;
      let total_var = 0;
      for (const d of datasets) {
        const vars = await api.variable.daftar(d.id);
        total_var += vars.length;
      }
      jumlah_variable = total_var;
      try {
        const inds = await api.indicator.daftar();
        jumlah_indikator = inds.length;
        jumlah_usang = await api.indicator.jumlahUsang();
      } catch (e) {
        console.error('Gagal memuat ringkasan indikator:', e);
      }
    } catch (e) {
      console.error(e);
    } finally {
      loading = false;
    }
  });
</script>

<div class="p-6">
  <h1 class="text-xl font-semibold mb-6">Ringkasan</h1>
  {#if loading}
    <p class="text-sm" style="color:var(--muted)">Memuat...</p>
  {:else}
    <div class="grid grid-cols-3 gap-4 max-w-2xl">
      <div class="rounded-lg border p-4" style="background:var(--surface);border-color:var(--border)">
        <div class="text-2xl font-bold" style="color:var(--primary)">{jumlah_dataset}</div>
        <div class="text-sm mt-1" style="color:var(--muted)">Dataset</div>
      </div>
      <div class="rounded-lg border p-4" style="background:var(--surface);border-color:var(--border)">
        <div class="text-2xl font-bold" style="color:var(--primary)">{jumlah_variable}</div>
        <div class="text-sm mt-1" style="color:var(--muted)">Variabel</div>
      </div>
      <div class="rounded-lg border p-4" style="background:var(--surface);border-color:var(--border)">
        <div class="text-2xl font-bold" style="color:var(--primary)">{jumlah_indikator}</div>
        <div class="text-sm mt-1" style="color:var(--muted)">Indikator</div>
        {#if jumlah_usang > 0}
          <a href="/intelijen" class="text-xs mt-1 inline-block" style="color:var(--warning)">
            {jumlah_usang} hasil perlu dihitung ulang
          </a>
        {/if}
      </div>
    </div>
  {/if}
</div>
