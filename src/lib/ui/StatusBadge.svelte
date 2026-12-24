<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Lencana status dengan warna tetap per status siklus (docs/spec/navigasi-dan-tampilan.md). -->
<script lang="ts">
	import { label } from '#lib/labels';

	let { status }: { status: string | null } = $props();

	const WARNA: Record<string, string> = {
		draft: 'bg-gray-100 text-gray-700',
		draf: 'bg-gray-100 text-gray-700',
		diperiksa: 'bg-blue-100 text-blue-800',
		terverifikasi: 'bg-blue-100 text-blue-800',
		disetujui: 'bg-green-100 text-green-800',
		diserahkan: 'bg-green-800 text-white',
		dipublikasikan: 'bg-green-100 text-green-800',
		diterima: 'bg-green-900 text-white',
		dikembalikan: 'bg-red-100 text-red-700'
	};
</script>

<span
	class="inline-block whitespace-nowrap px-2 py-0.5 rounded-full text-xs font-medium {WARNA[
		status ?? ''
	] ?? 'bg-gray-100 text-gray-700'}"
>
	{status ? label('status_dataset', status) : 'Belum ada data'}
</span>
