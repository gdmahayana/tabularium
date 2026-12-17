<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- Lencana status dengan warna tetap per status siklus (docs/spec/navigasi-dan-tampilan.md). -->
<script lang="ts">
	import { label } from '#lib/labels';

	let { status }: { status: string } = $props();

	const WARNA: Record<string, string> = {
		draft: 'bg-gray-100 text-gray-700',
		draf: 'bg-gray-100 text-gray-700',
		diperiksa: 'bg-yellow-100 text-yellow-800',
		terverifikasi: 'bg-blue-100 text-blue-700',
		disetujui: 'bg-blue-100 text-blue-700',
		diserahkan: 'bg-purple-100 text-purple-700',
		dipublikasikan: 'bg-green-100 text-green-700',
		diterima: 'bg-green-100 text-green-700',
		dikembalikan: 'bg-red-100 text-red-700'
	};
</script>

<span
	class="px-2 py-0.5 rounded-full text-xs font-medium {WARNA[status] ??
		'bg-gray-100 text-gray-700'}"
>
	{label('status_dataset', status)}
</span>
