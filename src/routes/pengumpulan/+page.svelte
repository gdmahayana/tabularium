<script lang="ts">
  import ImporWizard from '#lib/Impor.svelte';
  import IsiLangsung from '#lib/IsiLangsung.svelte';
  import Tabs from '#lib/ui/Tabs.svelte';
  let tab = $state<'impor' | 'manual'>('impor');
</script>

<div class="p-6">
  <h1 class="text-xl font-semibold mb-1">Templat dan impor</h1>
  <p class="text-sm mb-5" style="color:var(--muted)">
    Masukkan data ke dataset lewat berkas Excel atau CSV, atau diketik langsung.
  </p>
  <Tabs
    tabs={[{ nilai: 'impor', label: 'Impor data' }, { nilai: 'manual', label: 'Isi langsung' }]}
    bind:aktif={tab}
    jaga
  />

  {#if tab === 'impor'}
    <ImporWizard />
  {:else}
    <IsiLangsung />
  {/if}
</div>