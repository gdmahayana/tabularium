<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '#lib/api';
  import { judulCadangan, namaDariJalur } from '#lib/format';
  import ConfirmDialog from '#lib/ui/ConfirmDialog.svelte';

  let backups = $state<string[]>([]);
  let loading  = $state(false);
  let pesan    = $state('');
  let error    = $state('');

  async function muat() {
    try { backups = await api.backup.daftar(); }
    catch (e) { error = String(e); }
  }

  async function buat_backup() {
    loading = true; pesan = ''; error = '';
    try {
      const path = await api.backup.buat();
      pesan = `Cadangan berhasil dibuat: ${judulCadangan(path)}.`;
      await muat();
    } catch (e) { error = String(e); }
    finally { loading = false; }
  }

  let restore_path = $state('');
  let dlg_restore = $state(false);

  function restore(path: string) {
    restore_path = path;
    dlg_restore = true;
  }

  async function konfirmasi_restore() {
    error = '';
    await api.backup.restore(restore_path);
    pesan = 'Pemulihan berhasil. Tutup lalu buka kembali aplikasi agar semua halaman memuat data hasil pemulihan.';
    await muat();
  }

  onMount(muat);
</script>

<div class="p-6">
  <h1 class="text-xl font-semibold mb-1">Cadangan dan pengaturan</h1>
  <p class="text-sm mb-6" style="color:var(--muted)">Buat cadangan data dan pulihkan bila diperlukan.</p>

  {#if pesan}<div class="mb-4 p-3 rounded-lg text-sm bg-green-50 text-green-700">{pesan}</div>{/if}
  {#if error}<p class="text-sm text-red-600 mb-4">{error}</p>{/if}

  <div class="max-w-lg">
    <div class="flex items-center justify-between mb-4">
      <h2 class="font-medium">Cadangan dan pemulihan</h2>
      <button onclick={buat_backup} disabled={loading}
        class="px-3 py-1.5 text-sm rounded-md text-white" style="background:var(--primary)">
        {loading ? 'Memproses…' : '+ Buat cadangan'}
      </button>
    </div>

    <p class="text-sm mb-4" style="color:var(--muted)">
      Database dan cadangannya belum dienkripsi aplikasi. Bila memuat data pribadi, aktifkan enkripsi disk
      (BitLocker di Windows) dan simpan cadangan di tempat yang terkunci. Data orang yang sudah dihapus masih
      ada di cadangan yang dibuat sebelumnya, jadi hapus juga cadangan itu bila tidak diperlukan.
    </p>

    {#if backups.length === 0}
      <p class="text-sm" style="color:var(--muted)">Belum ada cadangan.</p>
    {:else}
      <div class="border rounded-lg overflow-hidden" style="border-color:var(--border)">
        {#each backups as b, i}
          <div class="flex items-center justify-between px-4 py-2.5 text-sm
                      {i > 0 ? 'border-t' : ''}" style="border-color:var(--border)">
            <span title={namaDariJalur(b)}>{judulCadangan(b)}</span>
            <button onclick={() => restore(b)}
              class="text-xs text-amber-600 hover:underline">Pulihkan</button>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<ConfirmDialog
  bind:terbuka={dlg_restore}
  judul="Pulihkan dari cadangan ini?"
  pesan={`Cadangan: ${judulCadangan(restore_path)}\n\nSeluruh data saat ini akan diganti dengan isi cadangan. Buat cadangan baru dulu bila data sekarang masih diperlukan.`}
  labelKonfirmasi="Pulihkan"
  bahaya
  onkonfirmasi={konfirmasi_restore}
/>
