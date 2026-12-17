<script lang="ts">
  import ImporWizard from '#lib/Impor.svelte';
  import Tabs from '#lib/ui/Tabs.svelte';
  let tab = $state<'impor' | 'manual'>('impor');
</script>

<div class="p-6">
  <h1 class="text-xl font-semibold mb-1">Template dan Impor</h1>
  <p class="text-sm mb-5" style="color:var(--muted)">
    Masukkan data ke dataset — lewat impor file atau input manual baris per baris.
  </p>
  <Tabs
    tabs={[{ nilai: 'impor', label: 'Impor File' }, { nilai: 'manual', label: 'Input Manual' }]}
    bind:aktif={tab}
  />

  {#if tab === 'impor'}
    <ImporWizard />
  {:else}
    <div class="rounded-lg border p-10 text-center" style="border-color:var(--border)">
      <p class="font-medium mb-1">Input Manual</p>
      <p class="text-sm" style="color:var(--muted)">
        Pilih dataset dan isi nilai satu per satu. Tersedia di pembaruan berikutnya.
      </p>
    </div>
  {/if}
</div>